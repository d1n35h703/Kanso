import { EntityMutationDto, EntityMutationRow, Env, GenericCapturePayload, PullResponse } from "../types";
import { validateSyncBearerToken } from "../auth";

const UUID_V4_REGEX = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

export async function handleSyncPull(request: Request, env: Env): Promise<Response> {
  if (request.method !== "GET") {
    return new Response(JSON.stringify({ error: "method_not_allowed" }), {
      status: 405,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 1. Bearer Token Authentication
  if (!validateSyncBearerToken(request, env)) {
    return new Response(JSON.stringify({ error: "unauthorized" }), {
      status: 401,
      headers: { "Content-Type": "application/json" }
    });
  }

  const url = new URL(request.url);
  const afterParam = url.searchParams.get("after") || "0";
  const limitParam = url.searchParams.get("limit") || "50";
  const mutationsAfterParam = url.searchParams.get("mutations_after") || "0";
  const mutationsLimitParam = url.searchParams.get("mutations_limit") || "50";
  const deviceIdParam = url.searchParams.get("device_id") || "";

  const after = Math.max(0, parseInt(afterParam, 10) || 0);
  const limit = Math.min(100, Math.max(1, parseInt(limitParam, 10) || 50));
  const mutationsAfter = Math.max(0, parseInt(mutationsAfterParam, 10) || 0);
  const mutationsLimit = Math.min(100, Math.max(1, parseInt(mutationsLimitParam, 10) || 50));
  const callingDeviceId = deviceIdParam.trim();

  if (callingDeviceId.length > 0 && !UUID_V4_REGEX.test(callingDeviceId)) {
    return new Response(JSON.stringify({
      error: "invalid_device_id",
      message: `device_id must be a valid UUID v4 string; received: '${deviceIdParam}'`
    }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  const canonicalCallingDeviceId = callingDeviceId.toLowerCase();

  try {
    // 2. Query Phase 6 captures with seq > after in strictly ascending order
    const { results: captureRows } = await env.DB.prepare(
      "SELECT seq, source, external_id, payload, received_at FROM captures WHERE seq > ? ORDER BY seq ASC LIMIT ?"
    ).bind(after, limit).all();

    // Query durable capture sequence high-water mark (survives capture pruning)
    const captureHeadRow = await env.DB.prepare(
      "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'"
    ).first();
    const headSeq = captureHeadRow && typeof captureHeadRow.head_seq === "number" ? captureHeadRow.head_seq : 0;

    const captures = (captureRows || []).map((row) => {
      let parsedPayload: GenericCapturePayload;
      try {
        parsedPayload = JSON.parse(row.payload as string);
      } catch {
        parsedPayload = { raw_text: String(row.payload) };
      }

      return {
        seq: row.seq as number,
        source: row.source as string,
        external_id: row.external_id as string,
        payload: parsedPayload,
        received_at: row.received_at as number
      };
    });

    const lastCaptureSeq = captures.length > 0 ? captures[captures.length - 1].seq : after;
    const hasMore = captures.length === limit && lastCaptureSeq < headSeq;

    // 3. Query Phase 7 entity mutations in ascending sequence order
    const { results: mutationRowsRaw } = await env.DB.prepare(
      `SELECT mutation_seq, mutation_id, device_id, entity_type, entity_id,
              operation, base_version, version, sync_hash, payload, created_at
         FROM entity_mutations
        WHERE mutation_seq > ?
        ORDER BY mutation_seq ASC
        LIMIT ?`
    ).bind(mutationsAfter, mutationsLimit).all();

    const mutationRows = (mutationRowsRaw || []) as unknown as EntityMutationRow[];

    // Query durable entity mutation sequence high-water mark
    const mutationHeadRow = await env.DB.prepare(
      "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
    ).first();
    const serverHeadMutationSeq = mutationHeadRow && typeof mutationHeadRow.head_seq === "number" ? mutationHeadRow.head_seq : 0;

    const maxMutationSeq = mutationRows.length > 0 ? mutationRows[mutationRows.length - 1].mutation_seq : mutationsAfter;
    const hasMoreMutations = mutationRows.length === mutationsLimit && maxMutationSeq < serverHeadMutationSeq;

    // Filter out calling device's own mutations to avoid redundant processing
    const filteredMutations = mutationRows.filter(
      (row) => !canonicalCallingDeviceId || row.device_id !== canonicalCallingDeviceId
    );

    const formattedMutations: EntityMutationDto[] = filteredMutations.map((row) => {
      let parsedPayload: unknown;
      try {
        parsedPayload = JSON.parse(row.payload);
      } catch {
        parsedPayload = row.payload;
      }

      return {
        mutation_seq: row.mutation_seq,
        mutation_id: row.mutation_id,
        device_id: row.device_id,
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        operation: row.operation as EntityMutationDto["operation"],
        base_version: row.base_version,
        version: row.version,
        sync_hash: row.sync_hash,
        payload: parsedPayload,
        created_at: row.created_at
      };
    });

    const responsePayload: PullResponse = {
      captures,
      after,
      limit,
      server_head_seq: headSeq,
      has_more: hasMore,
      mutations: formattedMutations,
      mutations_after: maxMutationSeq,
      server_head_mutation_seq: serverHeadMutationSeq,
      has_more_mutations: hasMoreMutations
    };

    return new Response(JSON.stringify(responsePayload), {
      status: 200,
      headers: { "Content-Type": "application/json" }
    });
  } catch (err: unknown) {
    console.error("[SyncPull] Internal error:", err);
    return new Response(JSON.stringify({
      error: "pull_failed",
      message: "An internal error occurred while retrieving captures."
    }), {
      status: 500,
      headers: { "Content-Type": "application/json" }
    });
  }
}

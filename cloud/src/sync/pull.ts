import { EntityMutationDto, EntityMutationRow, Env, GenericCapturePayload, PullResponse } from "../types";
import { isValidUuidV4, jsonResponse, requireMethodAndAuth, safeJsonParse } from "./http";

export async function handleSyncPull(request: Request, env: Env): Promise<Response> {
  const authError = requireMethodAndAuth(request, env, "GET");
  if (authError) return authError;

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

  if (callingDeviceId.length > 0 && !isValidUuidV4(callingDeviceId)) {
    return jsonResponse(
      {
        error: "invalid_device_id",
        message: `device_id must be a valid UUID v4 string; received: '${deviceIdParam}'`
      },
      400
    );
  }

  const canonicalCallingDeviceId = callingDeviceId.toLowerCase();

  try {
    // Execute all 4 independent D1 reads in a single batched round-trip
    const [captureResult, captureHeadResult, mutationResult, mutationHeadResult] = await env.DB.batch([
      env.DB.prepare(
        "SELECT seq, source, external_id, payload, received_at FROM captures WHERE seq > ? ORDER BY seq ASC LIMIT ?"
      ).bind(after, limit),
      env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'"
      ),
      env.DB.prepare(
        `SELECT mutation_seq, mutation_id, device_id, entity_type, entity_id,
                operation, base_version, version, sync_hash, payload, created_at
           FROM entity_mutations
          WHERE mutation_seq > ?
          ORDER BY mutation_seq ASC
          LIMIT ?`
      ).bind(mutationsAfter, mutationsLimit),
      env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      )
    ]);

    const captureRows = (captureResult.results || []) as Array<Record<string, unknown>>;
    const captureHeadRow = (captureHeadResult.results?.[0] ?? null) as { head_seq?: unknown } | null;
    const headSeq = captureHeadRow && typeof captureHeadRow.head_seq === "number" ? captureHeadRow.head_seq : 0;

    const captures = captureRows.map((row) => ({
      seq: row.seq as number,
      source: row.source as string,
      external_id: row.external_id as string,
      payload: safeJsonParse<GenericCapturePayload>(row.payload as string, {
        raw_text: String(row.payload)
      }),
      received_at: row.received_at as number
    }));

    const lastCaptureSeq = captures.length > 0 ? captures[captures.length - 1].seq : after;
    const hasMore = captures.length === limit && lastCaptureSeq < headSeq;

    const mutationRows = (mutationResult.results || []) as unknown as EntityMutationRow[];
    const mutationHeadRow = (mutationHeadResult.results?.[0] ?? null) as { head_seq?: unknown } | null;
    const serverHeadMutationSeq =
      mutationHeadRow && typeof mutationHeadRow.head_seq === "number" ? mutationHeadRow.head_seq : 0;

    const maxMutationSeq =
      mutationRows.length > 0 ? mutationRows[mutationRows.length - 1].mutation_seq : mutationsAfter;
    const hasMoreMutations =
      mutationRows.length === mutationsLimit && maxMutationSeq < serverHeadMutationSeq;

    // Filter out calling device's own mutations to avoid redundant processing
    const filteredMutations = mutationRows.filter(
      (row) => !canonicalCallingDeviceId || row.device_id !== canonicalCallingDeviceId
    );

    const formattedMutations: EntityMutationDto[] = filteredMutations.map((row) => ({
      mutation_seq: row.mutation_seq,
      mutation_id: row.mutation_id,
      device_id: row.device_id,
      entity_type: row.entity_type,
      entity_id: row.entity_id,
      operation: row.operation as EntityMutationDto["operation"],
      base_version: row.base_version,
      version: row.version,
      sync_hash: row.sync_hash,
      payload: safeJsonParse<unknown>(row.payload, row.payload),
      created_at: row.created_at
    }));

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

    return jsonResponse(responsePayload, 200);
  } catch (err: unknown) {
    console.error("[SyncPull] Internal error:", err);
    return jsonResponse(
      {
        error: "pull_failed",
        message: "An internal error occurred while retrieving captures."
      },
      500
    );
  }
}

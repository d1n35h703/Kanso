import React from "react";
import { ActiveConflictRecord } from "../../types/inbox";
import { Card } from "../ui/Card";
import { Button } from "../ui/Button";
import {
  ArrowRight,
  CheckCircle2,
  Globe,
  FolderGit2,
  Lightbulb,
  Gamepad2,
  Film,
  Tv,
  Sparkles,
  BookOpen,
  RefreshCw,
  ShieldAlert,
} from "lucide-react";

interface ConflictsListProps {
  conflicts: ActiveConflictRecord[];
  isLoading: boolean;
  onRefresh: () => void;
  onSelectConflict: (conflict: ActiveConflictRecord) => void;
}

const ENTITY_ICONS: Record<string, React.ComponentType<{ className?: string }>> = {
  website: Globe,
  project: FolderGit2,
  idea: Lightbulb,
  game: Gamepad2,
  movie: Film,
  series: Tv,
  anime: Sparkles,
  book: BookOpen,
};

export function ConflictsList({
  conflicts,
  isLoading,
  onRefresh,
  onSelectConflict,
}: ConflictsListProps) {
  if (isLoading && conflicts.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center p-12 text-center text-muted-foreground space-y-3">
        <RefreshCw className="w-8 h-8 animate-spin text-amber-500" />
        <p className="text-sm">Loading active synchronization conflicts...</p>
      </div>
    );
  }

  if (conflicts.length === 0) {
    return (
      <Card className="flex flex-col items-center justify-center p-12 text-center space-y-3 border-dashed border-border/60 bg-muted/20">
        <div className="p-3 rounded-full bg-[var(--color-ok-soft)] text-emerald-500">
          <CheckCircle2 className="w-8 h-8" />
        </div>
        <div className="space-y-1">
          <h3 className="text-base font-semibold text-foreground">Zero Active Conflicts</h3>
          <p className="text-xs text-muted-foreground max-w-sm">
            All entity replicas match between your local database and the replication store. No owner intervention is needed.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={onRefresh} className="mt-2 text-xs">
          <RefreshCw className="w-3.5 h-3.5 mr-1.5" />
          Refresh Status
        </Button>
      </Card>
    );
  }

  return (
    <div className="space-y-4">
      {/* Header Controls */}
      <div className="flex items-center justify-between pb-2 border-b border-border/40">
        <div className="flex items-center gap-2">
          <span className="text-sm font-semibold text-foreground">
            {conflicts.length} Pending {conflicts.length === 1 ? "Conflict" : "Conflicts"}
          </span>
          <span className="px-2 py-0.5 text-[10px] font-mono rounded bg-[var(--color-accent-soft)] text-amber-500 font-bold uppercase">
            Action Required
          </span>
        </div>

        <Button
          variant="ghost"
          size="sm"
          onClick={onRefresh}
          disabled={isLoading}
          className="text-xs text-muted-foreground hover:text-foreground"
        >
          <RefreshCw className={`w-3.5 h-3.5 mr-1.5 ${isLoading ? "animate-spin" : ""}`} />
          Refresh
        </Button>
      </div>

      {/* List */}
      <div className="grid gap-3">
        {conflicts.map((c) => {
          const Icon = ENTITY_ICONS[c.entity_type] || Globe;
          const diffKeys = Object.keys(c.field_diff || {});
          const title =
            c.local_payload?.title ||
            c.remote_payload?.title ||
            c.local_payload?.url ||
            c.remote_payload?.url ||
            c.entity_id;

          const isRemoteTombstone =
            !c.remote_payload ||
            Object.keys(c.remote_payload).length === 0 ||
            c.remote_payload.is_deleted === true;

          const isLocalTombstone =
            !c.local_payload ||
            Object.keys(c.local_payload).length === 0 ||
            c.local_payload.is_deleted === true;

          return (
            <Card
              key={c.id}
              className="p-4 transition-colors hover:border-amber-500/40 bg-card border-border flex flex-col sm:flex-row sm:items-center justify-between gap-4"
            >
              <div className="flex items-start gap-3.5 min-w-0">
                <div className="p-2.5 rounded-[2px] bg-muted text-muted-foreground shrink-0 mt-0.5">
                  <Icon className="w-5 h-5 text-amber-500" />
                </div>

                <div className="space-y-1.5 min-w-0">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="font-mono text-[10px] uppercase font-semibold px-2 py-0.5 rounded bg-muted text-muted-foreground">
                      {c.entity_type}
                    </span>

                    <h4 className="text-sm font-semibold text-foreground truncate max-w-md">
                      {title}
                    </h4>

                    {isRemoteTombstone && (
                      <span className="px-1.5 py-0.5 text-[10px] font-mono rounded bg-destructive/10 text-destructive border border-destructive/20 font-bold uppercase flex items-center gap-1">
                        <ShieldAlert className="w-3 h-3" />
                        Remote Tombstone
                      </span>
                    )}

                    {isLocalTombstone && !isRemoteTombstone && (
                      <span className="px-1.5 py-0.5 text-[10px] font-mono rounded bg-[var(--color-accent-soft)] text-amber-500 border border-amber-500/20 font-bold uppercase">
                        Local Tombstone
                      </span>
                    )}
                  </div>

                  {/* Versions and Diff Details */}
                  <div className="flex items-center gap-3 text-xs text-muted-foreground flex-wrap">
                    <span className="text-amber-500 font-medium">Local: v{c.local_version}</span>
                    <span>vs</span>
                    <span className="text-blue-500 font-medium">Remote: v{c.remote_version}</span>
                    <span>•</span>
                    <span className="bg-muted/60 px-1.5 py-0.5 rounded text-[11px] font-medium text-foreground">
                      {diffKeys.length} {diffKeys.length === 1 ? "field differs" : "fields differ"}
                      {diffKeys.length > 0 && `: ${diffKeys.slice(0, 3).join(", ")}${diffKeys.length > 3 ? "..." : ""}`}
                    </span>
                  </div>

                  <div className="text-[11px] text-muted-foreground/70 font-mono">
                    Remote Peer: {c.remote_device_id ? c.remote_device_id.slice(0, 8) : "unknown"}... • {new Date(c.created_at).toLocaleString()}
                  </div>
                </div>
              </div>

              {/* Action Button */}
              <Button
                variant="outline"
                size="sm"
                onClick={() => onSelectConflict(c)}
                className="shrink-0 flex items-center gap-1.5 border-amber-500/30 hover:border-amber-500 hover:bg-[var(--color-accent-soft)] text-foreground font-medium"
              >
                Review Conflict
                <ArrowRight className="w-4 h-4 text-amber-500" />
              </Button>
            </Card>
          );
        })}
      </div>
    </div>
  );
}

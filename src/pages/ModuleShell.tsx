import { Card, CardHeader, CardTitle, CardDescription, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { LucideIcon } from "lucide-react";

interface ModuleShellProps {
  title: string;
  description: string;
  phaseScheduled: string;
  icon: LucideIcon;
  features: string[];
}

export function ModuleShell({
  title,
  description,
  phaseScheduled,
  icon: Icon,
  features,
}: ModuleShellProps) {
  return (
    <div className="space-y-6 max-w-6xl mx-auto">
      {/* Module Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-5 border-b border-[#202428]">
        <div className="flex items-center gap-3.5">
          <div className="w-10 h-10 rounded-xl bg-[#191d20] border border-[#2d3338] flex items-center justify-center text-[#d98b48]">
            <Icon className="w-5 h-5" />
          </div>
          <div>
            <div className="flex items-center gap-2.5">
              <h1 className="text-lg font-bold text-[#f3f0ea]">{title}</h1>
              <Badge variant="accent">{phaseScheduled}</Badge>
            </div>
            <p className="text-xs text-[#a3a6a8] mt-0.5">{description}</p>
          </div>
        </div>
      </div>

      {/* Module Overview Card */}
      <Card className="bg-[#191d20]/80">
        <CardHeader>
          <CardTitle className="text-sm">Module Blueprint & Planned Capabilities</CardTitle>
          <CardDescription>
            This module route is wired into the application shell navigation and ready for domain integration.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {features.map((feature, idx) => (
              <div
                key={idx}
                className="flex items-start gap-2.5 p-3 rounded-lg bg-[#101214] border border-[#202428] text-xs"
              >
                <span className="w-1.5 h-1.5 rounded-full bg-[#d98b48] mt-1.5 shrink-0" />
                <span className="text-[#f3f0ea]">{feature}</span>
              </div>
            ))}
          </div>

          <div className="p-3.5 rounded-lg bg-[#101214] border border-[#2d3338] text-[11px] text-[#747a7d] flex items-center justify-between">
            <span>Engineering Discipline: In accordance with Phase 2 scope boundaries, media logic and external APIs remain deferred until designated phases.</span>
            <span className="font-mono text-[#d98b48]">Shell Verified</span>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

import { Card, CardHeader, CardTitle, CardDescription, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { Database, ShieldCheck, Keyboard, Cpu } from "lucide-react";

interface SettingsPageProps {
  appInfo: {
    name: string;
    version: string;
    environment: string;
    timestamp: string;
  } | null;
  dbStatus: {
    path: string;
    session_count: number;
    event_count: number;
    metadata: Record<string, string>;
  } | null;
}

export function SettingsPage({ appInfo, dbStatus }: SettingsPageProps) {
  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div>
        <h1 className="text-xl font-bold text-[#f3f0ea]">System Settings & Preferences</h1>
        <p className="text-xs text-[#a3a6a8] mt-1">
          Local configuration, database inspection, and application parameters.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        {/* Card 1: Storage & SQLite Inspection */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Database className="w-4 h-4 text-[#d98b48]" />
              <CardTitle>Storage & Local Database</CardTitle>
            </div>
            <CardDescription>
              Local SQLite database path resolved in compliance with XDG Base Directory Specification.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 font-mono text-xs">
            <div className="p-2.5 rounded bg-[#101214] border border-[#202428] break-all">
              <span className="text-[#747a7d] block text-[10px] uppercase tracking-wider mb-1">
                Active Database Path
              </span>
              <span className="text-[#f0b77d]">{dbStatus?.path ?? "Resolving..."}</span>
            </div>

            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Schema Version:</span>
              <span className="text-[#f3f0ea]">{dbStatus?.metadata.schema_version ?? "1.0.0"}</span>
            </div>

            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Journal Mode:</span>
              <span className="text-emerald-400">WAL (Write-Ahead Logging)</span>
            </div>

            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Lifetime Sessions:</span>
              <span className="text-[#f3f0ea]">{dbStatus?.session_count ?? 0}</span>
            </div>
          </CardContent>
        </Card>

        {/* Card 2: Environment & Runtime */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Cpu className="w-4 h-4 text-[#d98b48]" />
              <CardTitle>Desktop Environment</CardTitle>
            </div>
            <CardDescription>Target operating system and windowing environment details.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Application:</span>
              <span className="text-[#f3f0ea]">{appInfo?.name ?? "Personal Desktop Hub"}</span>
            </div>
            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Version:</span>
              <span className="font-mono text-[#d98b48]">{appInfo?.version ?? "0.1.0"}</span>
            </div>
            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Environment:</span>
              <span className="text-[#f3f0ea]">{appInfo?.environment ?? "Arch Linux / Wayland"}</span>
            </div>
            <div className="flex justify-between py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8]">Framework:</span>
              <span className="text-[#f3f0ea]">Tauri 2 + React 19 + Vite 6</span>
            </div>
          </CardContent>
        </Card>

        {/* Card 3: Security & Cost Boundaries */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-emerald-400" />
              <CardTitle>Security Boundaries</CardTitle>
            </div>
            <CardDescription>Enforced architecture rules and privacy constraints.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2.5 text-xs">
            <div className="flex items-center justify-between p-2 rounded bg-[#101214] border border-[#202428]">
              <span className="text-[#a3a6a8]">Frontend Shell Execution</span>
              <Badge variant="subtle">Disabled (0 Access)</Badge>
            </div>
            <div className="flex items-center justify-between p-2 rounded bg-[#101214] border border-[#202428]">
              <span className="text-[#a3a6a8]">Frontend Secret Exposure</span>
              <Badge variant="subtle">None (0 Keys)</Badge>
            </div>
            <div className="flex items-center justify-between p-2 rounded bg-[#101214] border border-[#202428]">
              <span className="text-[#a3a6a8]">Cloud Monthly Budget</span>
              <Badge variant="accent">Strict ₹0/month</Badge>
            </div>
            <div className="flex items-center justify-between p-2 rounded bg-[#101214] border border-[#202428]">
              <span className="text-[#a3a6a8]">Repository Access Mode</span>
              <Badge variant="subtle">Strict Read-Only</Badge>
            </div>
          </CardContent>
        </Card>

        {/* Card 4: Keyboard Navigation */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Keyboard className="w-4 h-4 text-[#d98b48]" />
              <CardTitle>Keyboard Shortcuts</CardTitle>
            </div>
            <CardDescription>Keyboard-first navigation shortcuts supported globally.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2.5 text-xs font-mono">
            <div className="flex justify-between items-center py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8] font-sans">Open Command Palette:</span>
              <kbd className="px-2 py-0.5 rounded bg-[#101214] border border-[#2d3338] text-[#f0b77d] text-[11px]">
                Ctrl + K
              </kbd>
            </div>
            <div className="flex justify-between items-center py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8] font-sans">Toggle Sidebar:</span>
              <kbd className="px-2 py-0.5 rounded bg-[#101214] border border-[#2d3338] text-[#f0b77d] text-[11px]">
                Ctrl + B
              </kbd>
            </div>
            <div className="flex justify-between items-center py-1 border-b border-[#202428]">
              <span className="text-[#a3a6a8] font-sans">Close Modals / Overlays:</span>
              <kbd className="px-2 py-0.5 rounded bg-[#101214] border border-[#2d3338] text-[#f0b77d] text-[11px]">
                Escape
              </kbd>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}

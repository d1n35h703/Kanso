import { useState, useEffect, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Bot,
  Cpu,
  Cloud,
  ShieldCheck,
  ShieldAlert,
  Send,
  Sparkles,
  CheckCircle2,
  XCircle,
  AlertTriangle,
  RefreshCw,
  Lightbulb,
  FolderGit2,
  CheckSquare,
  Lock,
  Trash2,
} from 'lucide-react';
import { Button } from '../components/ui/Button';
import { Badge } from '../components/ui/Badge';
import { HardwareSwitch } from '../components/ui/HardwareSwitch';
import type {
  PlatformAiStatus,
  PrivacyAnalysis,
  RoutedInferenceResult,
  AiProposalAction,
  ConfirmedActionResult,
} from '../types/ai';

interface ChatMessage {
  id: string;
  sender: 'user' | 'assistant';
  text: string;
  timestamp: string;
  privacy?: PrivacyAnalysis;
  routedResult?: RoutedInferenceResult;
  proposal?: AiProposalAction;
  appliedResult?: ConfirmedActionResult;
}

interface AiPageProps {
  isTauriEnv?: boolean;
}

export function AiPage({ isTauriEnv = true }: AiPageProps) {
  const [platformStatus, setPlatformStatus] = useState<PlatformAiStatus | null>(null);
  const [loadingStatus, setLoadingStatus] = useState(false);
  const [cloudConsent, setCloudConsent] = useState(false);
  const [promptInput, setPromptInput] = useState('');
  const [liveSensitivity, setLiveSensitivity] = useState<PrivacyAnalysis | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // 1. Fetch AI platform status
  const loadPlatformStatus = useCallback(async () => {
    if (!isTauriEnv) {
      setPlatformStatus({
        ollama_available: true,
        ollama_model: 'qwen3.5:0.8b',
        ollama_memory_mb: 8192,
        ollama_memory_sufficient: true,
        cloud_provider_name: 'gemini-flash',
        cloud_quota_today: 0,
        cloud_quota_limit: 1500,
        cloud_quota_remaining: 1500,
        cloud_cost_inr: 0.0,
        providers: [
          {
            provider_name: 'local_ollama',
            available: true,
            is_local: true,
            detail: 'Active (qwen3.5:0.8b)',
          },
          {
            provider_name: 'gemini-flash',
            available: true,
            is_local: false,
            detail: 'Active (₹0.00 spent, 1500/1500 daily requests remaining)',
          },
          {
            provider_name: 'deterministic_heuristic',
            available: true,
            is_local: true,
            detail: 'Always available offline fallback',
          },
        ],
      });
      return;
    }

    try {
      setLoadingStatus(true);
      const status = await invoke<PlatformAiStatus>('get_ai_platform_status_cmd');
      setPlatformStatus(status);
      setErrorMsg(null);
    } catch (err) {
      console.error('Failed to load AI platform status:', err);
      setErrorMsg(String(err));
    } finally {
      setLoadingStatus(false);
    }
  }, [isTauriEnv]);

  useEffect(() => {
    loadPlatformStatus();
  }, [loadPlatformStatus]);

  // 2. Real-time sensitivity classification as user types (with cancellation guard)
  useEffect(() => {
    const trimmed = promptInput.trim();
    if (!trimmed) {
      setLiveSensitivity(null);
      return;
    }

    let cancelled = false;
    const timer = setTimeout(async () => {
      if (cancelled) return;
      if (!isTauriEnv) {
        setLiveSensitivity({
          level: trimmed.includes('sk-') ? 'secret' : trimmed.includes('fn ') ? 'private' : 'public',
          reasons: trimmed.includes('sk-')
            ? ['Detected API key']
            : trimmed.includes('fn ')
            ? ['Detected code syntax']
            : [],
          cloud_eligible_with_consent: !trimmed.includes('sk-'),
          cloud_eligible_without_consent: !trimmed.includes('sk-') && !trimmed.includes('fn '),
        });
        return;
      }

      try {
        const analysis = await invoke<PrivacyAnalysis>('classify_text_sensitivity_cmd', {
          text: trimmed,
        });
        if (!cancelled) {
          setLiveSensitivity(analysis);
        }
      } catch (e) {
        if (!cancelled) {
          console.error('Classification error:', e);
        }
      }
    }, 250);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [promptInput, isTauriEnv]);

  // 3. Submit prompt and generate structured proposal or answer
  const handleSendMessage = async (customPrompt?: string) => {
    const promptToSend = (customPrompt || promptInput).trim();
    if (!promptToSend || submitting) return;

    setErrorMsg(null);
    setSubmitting(true);

    const userMsgId = String(Date.now());
    const userMsg: ChatMessage = {
      id: userMsgId,
      sender: 'user',
      text: promptToSend,
      timestamp: new Date().toLocaleTimeString(),
      privacy: liveSensitivity || undefined,
    };

    setMessages((prev) => [...prev, userMsg]);
    if (!customPrompt) setPromptInput('');

    try {
      if (!isTauriEnv) {
        // Mock UI response
        setTimeout(() => {
          const isAction = promptToSend.startsWith('Create idea:') || promptToSend.startsWith('Create project:');
          const assistantMsg: ChatMessage = {
            id: String(Date.now() + 1),
            sender: 'assistant',
            text: isAction
              ? `I have drafted a proposal for: ${promptToSend}`
              : `Mock response for: ${promptToSend}`,
            timestamp: new Date().toLocaleTimeString(),
            routedResult: {
              response: `Response to ${promptToSend}`,
              provider_used: 'local_ollama',
              provenance: 'local_model',
              model_used: 'qwen3.5:0.8b',
              privacy_analysis: {
                level: 'public',
                reasons: [],
                cloud_eligible_with_consent: true,
                cloud_eligible_without_consent: true,
              },
              routing_rationale: 'Local Ollama execution',
              duration_ms: 120,
              cost_inr: 0.0,
            },
            proposal: isAction
              ? {
                  id: 'mock-prop-1',
                  action_type: promptToSend.startsWith('Create idea:') ? 'create_idea' : 'create_project',
                  title: promptToSend,
                  summary: `Proposed action based on intent: "${promptToSend}"`,
                  payload: { title: promptToSend, raw_input: promptToSend },
                  status: 'pending',
                  provenance: 'mock',
                  model_used: 'qwen3.5:0.8b',
                  created_at: new Date().toISOString(),
                }
              : undefined,
          };
          setMessages((prev) => [...prev, assistantMsg]);
          setSubmitting(false);
        }, 500);
        return;
      }

      // Check if prompt is a structured intent command
      const isActionCommand =
        promptToSend.startsWith('Create idea:') ||
        promptToSend.startsWith('Idea:') ||
        promptToSend.startsWith('Create project:') ||
        promptToSend.startsWith('Add task:');

      if (isActionCommand) {
        const proposal = await invoke<AiProposalAction>('generate_ai_action_proposal_cmd', {
          prompt: promptToSend,
          userConsentForCloud: cloudConsent,
        });

        const assistantMsg: ChatMessage = {
          id: String(Date.now() + 1),
          sender: 'assistant',
          text: `I have prepared a structured proposal for your review. In accordance with repository invariants, no database changes will be made until you explicitly confirm.`,
          timestamp: new Date().toLocaleTimeString(),
          proposal,
        };

        setMessages((prev) => [...prev, assistantMsg]);
      } else {
        const routedResult = await invoke<RoutedInferenceResult>('execute_routed_prompt_cmd', {
          prompt: promptToSend,
          userConsentForCloud: cloudConsent,
          preferredProvider: 'auto',
        });

        const assistantMsg: ChatMessage = {
          id: String(Date.now() + 1),
          sender: 'assistant',
          text: routedResult.response,
          timestamp: new Date().toLocaleTimeString(),
          routedResult,
        };

        setMessages((prev) => [...prev, assistantMsg]);
      }

      // Refresh quota counters
      loadPlatformStatus();
    } catch (err) {
      console.error('Failed to execute AI prompt:', err);
      setErrorMsg(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  // 4. Confirm and apply proposal
  const handleConfirmProposal = async (proposal: AiProposalAction, msgId: string) => {
    try {
      if (!isTauriEnv) {
        setMessages((prev) =>
          prev.map((m) =>
            m.id === msgId && m.proposal
              ? {
                  ...m,
                  proposal: { ...m.proposal, status: 'applied' },
                  appliedResult: {
                    proposal_id: proposal.id,
                    entity_type: proposal.action_type,
                    entity_id: 'mock-id-123',
                    status: 'applied',
                    message: `Successfully applied ${proposal.title}`,
                  },
                }
              : m
          )
        );
        return;
      }

      const result = await invoke<ConfirmedActionResult>('confirm_ai_action_proposal_cmd', {
        proposal,
      });

      setMessages((prev) =>
        prev.map((m) =>
          m.id === msgId && m.proposal
            ? {
                ...m,
                proposal: { ...m.proposal, status: 'applied' },
                appliedResult: result,
              }
            : m
        )
      );
    } catch (err) {
      console.error('Failed to confirm proposal:', err);
      setErrorMsg(String(err));
    }
  };

  // 5. Dismiss proposal
  const handleDismissProposal = (msgId: string) => {
    setMessages((prev) =>
      prev.map((m) =>
        m.id === msgId && m.proposal
          ? {
              ...m,
              proposal: { ...m.proposal, status: 'rejected' },
            }
          : m
      )
    );
  };

  const feedEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    feedEndRef.current?.scrollIntoView?.({ behavior: 'smooth' });
  }, [messages]);

  return (
    <div className="flex flex-col h-full space-y-5 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 border-b border-[var(--color-rule-subtle)] pb-4">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-[var(--color-accent-soft)] flex items-center justify-center text-[var(--color-accent)] shrink-0">
            <Bot className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-xl font-bold tracking-tight text-[var(--color-ink)]">
              AI Assistant
            </h1>
            <p className="text-xs text-[var(--color-ink-2)]">
              Ask questions or quickly save ideas and tasks.
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {messages.length > 0 && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setMessages([])}
              className="flex items-center gap-1.5"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Clear Chat
            </Button>
          )}
          <Button
            variant="outline"
            size="sm"
            onClick={loadPlatformStatus}
            disabled={loadingStatus}
            className="flex items-center gap-1.5"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loadingStatus ? 'animate-spin' : ''}`} />
            Refresh
          </Button>
        </div>
      </div>

      {/* Status Indicators */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        {/* Local Ollama Card */}
        <div className="p-4 rounded-2xl spatial-card flex flex-col justify-between">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold text-[var(--color-muted)] flex items-center gap-1.5">
              <Cpu className="w-4 h-4 text-[var(--color-ok)]" /> Local AI (Ollama)
            </span>
            <Badge
              variant={platformStatus?.ollama_available ? 'success' : 'outline'}
              className={
                platformStatus?.ollama_available
                  ? 'bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-[var(--color-ok)]/40'
                  : 'bg-[var(--color-danger-soft)] text-[var(--color-danger)] border-[var(--color-danger)]/40'
              }
            >
              {platformStatus?.ollama_available ? 'Ready' : 'Offline'}
            </Badge>
          </div>
          <div>
            <div className="text-base font-semibold font-mono text-[var(--color-ink)]">
              {platformStatus?.ollama_model || 'qwen3.5:0.8b'}
            </div>
            <div className="text-xs text-[var(--color-muted)] mt-1 font-mono tabular-nums">
              RAM: {platformStatus ? `${platformStatus.ollama_memory_mb} MB free` : 'Checking...'}
              {platformStatus?.ollama_memory_sufficient === false && ' (Low RAM)'}
            </div>
          </div>
        </div>

        {/* Free Cloud Quota Card */}
        <div className="p-4 rounded-2xl spatial-card flex flex-col justify-between">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold text-[var(--color-muted)] flex items-center gap-1.5">
              <Cloud className="w-4 h-4 text-[var(--color-info)]" /> Free Cloud AI
            </span>
            <Badge variant="accent">
              ₹0 / Month
            </Badge>
          </div>
          <div>
            <div className="text-base font-semibold font-mono tabular-nums text-[var(--color-ink)]">
              {platformStatus ? `${platformStatus.cloud_quota_remaining} / ${platformStatus.cloud_quota_limit} calls left` : 'Checking...'}
            </div>
            <div className="text-xs text-[var(--color-muted)] mt-1">
              Always free — no paid fallback
            </div>
          </div>
        </div>

        {/* Privacy Card */}
        <div className="p-4 rounded-2xl spatial-card flex flex-col justify-between">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold text-[var(--color-muted)] flex items-center gap-1.5">
              <ShieldCheck className="w-4 h-4 text-[var(--color-accent)]" /> Privacy
            </span>
            <Badge variant="outline" className="text-[var(--color-ok)] border-emerald-500/30 bg-[var(--color-ok-soft)]">
              Protected
            </Badge>
          </div>
          <div>
            <div className="text-base font-medium text-foreground">
              Projects Stay Local
            </div>
            <div className="text-xs text-muted-foreground mt-1">
              Keys and private project files are never sent to cloud AI
            </div>
          </div>
        </div>
      </div>

      {/* Privacy Consent Banner */}
      <div className="rounded-2xl border border-amber-500/30 bg-[var(--color-accent-soft)] p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div className="flex items-start gap-3">
          <Lock className="w-5 h-5 text-[var(--color-accent)] mt-0.5 shrink-0" />
          <div className="text-xs sm:text-sm">
            <span className="font-semibold text-foreground">
              Project Privacy:
            </span>{' '}
            <span className="text-muted-foreground">
              Private project questions stay local by default. Turn this on only if you want free cloud AI to answer them when Ollama is offline.
            </span>
          </div>
        </div>
        <div className="flex items-center gap-2.5 shrink-0 text-xs font-medium text-foreground">
          <HardwareSwitch
            ariaLabel="Allow Cloud for Projects"
            checked={cloudConsent}
            onChange={setCloudConsent}
          />
          <span>Allow Cloud for Projects</span>
        </div>
      </div>

      {/* Error Banner */}
      {errorMsg && (
        <div className="rounded-2xl border border-red-500/30 bg-[var(--color-danger-soft)] p-4 text-xs text-[var(--color-danger)] flex items-center gap-2">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>{errorMsg}</span>
        </div>
      )}

      {/* Conversation Feed */}
      <div className="flex-1 min-h-[320px] max-h-[60vh] overflow-y-auto rounded-2xl spatial-card p-5 space-y-4">
        {messages.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-center p-8 space-y-3">
            <div className="p-3 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-accent)]">
              <Sparkles className="w-7 h-7" />
            </div>
            <h3 className="font-semibold text-[var(--color-ink)]">How can I help?</h3>
            <p className="text-xs text-[var(--color-muted)] max-w-md">
              Ask a question, or use a quick command to save an idea, project, or task.
            </p>
            <div className="flex flex-wrap justify-center gap-2 pt-2">
              <button
                type="button"
                onClick={() => handleSendMessage('Create idea: Local audio visualizer for Wayland')}
                className="text-xs px-3 py-1.5 rounded-xl border border-[var(--color-rule-subtle)] bg-[var(--color-paper)] hover:border-[var(--color-ink)] transition-colors text-[var(--color-ink-2)] hover:text-[var(--color-ink)] cursor-pointer"
              >
                Idea: Local audio visualizer
              </button>
              <button
                type="button"
                onClick={() => handleSendMessage('Create project: Distributed SQLite Backup Daemon')}
                className="text-xs px-3 py-1.5 rounded-xl border border-[var(--color-rule-subtle)] bg-[var(--color-paper)] hover:border-[var(--color-ink)] transition-colors text-[var(--color-ink-2)] hover:text-[var(--color-ink)] cursor-pointer"
              >
                Project: Backup Daemon
              </button>
              <button
                type="button"
                onClick={() => handleSendMessage('What is SQLite WAL mode and why is synchronous=FULL recommended?')}
                className="text-xs px-3 py-1.5 rounded-xl border border-[var(--color-rule-subtle)] bg-[var(--color-paper)] hover:border-[var(--color-ink)] transition-colors text-[var(--color-ink-2)] hover:text-[var(--color-ink)] cursor-pointer"
              >
                Explain SQLite WAL Mode
              </button>
            </div>
          </div>
        ) : (
          <>
          {messages.map((msg) => (
            <div
              key={msg.id}
              className={`flex flex-col ${
                msg.sender === 'user' ? 'items-end' : 'items-start'
              }`}
            >
              <div
                className={`max-w-[85%] rounded-xl p-4 space-y-2 ${
                  msg.sender === 'user'
                    ? 'bg-[var(--color-accent-soft)] border border-[var(--color-accent)]/35 text-[var(--color-ink)]'
                    : 'bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-ink)]'
                }`}
              >
                {/* Header row */}
                <div className="flex items-center justify-between gap-4 text-xs text-[var(--color-muted)]">
                  <span className="font-semibold flex items-center gap-1.5 text-[var(--color-ink-2)]">
                    {msg.sender === 'user' ? 'You' : 'Assistant'}
                  </span>
                  <div className="flex items-center gap-2">
                    {msg.privacy && (
                      <Badge
                        variant="outline"
                        className={
                          msg.privacy.level === 'secret'
                            ? 'border-[var(--color-danger)]/40 text-[var(--color-danger)] bg-[var(--color-danger-soft)]'
                            : msg.privacy.level === 'private'
                            ? 'border-[var(--color-accent)]/40 text-[var(--color-accent)] bg-[var(--color-accent-soft)]'
                            : 'border-[var(--color-ok)]/40 text-[var(--color-ok)] bg-[var(--color-ok-soft)]'
                        }
                      >
                        {msg.privacy.level.toUpperCase()}
                      </Badge>
                    )}
                    {msg.routedResult && (
                      <Badge variant="outline" className="border-[var(--color-info)]/40 text-[var(--color-info)] bg-[var(--color-info-soft)]">
                        {msg.routedResult.provider_used}
                      </Badge>
                    )}
                    <span className="font-mono text-[10px]">{msg.timestamp}</span>
                  </div>
                </div>

                {/* Message text */}
                <div className="text-sm whitespace-pre-wrap leading-relaxed">{msg.text}</div>

                {/* Proposal Action Card (Human-in-the-loop preview) */}
                {msg.proposal && (
                  <div className="mt-3 p-3.5 rounded-xl border border-[var(--color-accent)]/40 bg-[var(--color-accent-soft)] space-y-3">
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2 text-xs font-semibold text-[var(--color-accent)]">
                        {msg.proposal.action_type === 'create_idea' && <Lightbulb className="w-4 h-4" />}
                        {msg.proposal.action_type === 'create_project' && <FolderGit2 className="w-4 h-4" />}
                        {msg.proposal.action_type === 'create_task' && <CheckSquare className="w-4 h-4" />}
                        Structured Proposal ({msg.proposal.action_type})
                      </div>
                      <Badge
                        variant="outline"
                        className={
                          msg.proposal.status === 'applied'
                            ? 'border-[var(--color-ok)] text-[var(--color-ok)]'
                            : msg.proposal.status === 'rejected'
                            ? 'border-[var(--color-danger)] text-[var(--color-danger)]'
                            : 'border-[var(--color-accent)] text-[var(--color-accent)]'
                        }
                      >
                        {msg.proposal.status.toUpperCase()}
                      </Badge>
                    </div>

                    <div className="text-sm font-medium text-[var(--color-ink)]">{msg.proposal.title}</div>
                    <div className="text-xs text-[var(--color-ink-2)]">{msg.proposal.summary}</div>

                    {msg.proposal.status === 'pending' && (
                      <div className="flex items-center gap-2 pt-1">
                        <Button
                          size="sm"
                          variant="accent"
                          onClick={() => handleConfirmProposal(msg.proposal!, msg.id)}
                          className="flex items-center gap-1.5"
                        >
                          <CheckCircle2 className="w-3.5 h-3.5" /> Confirm & Apply
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => handleDismissProposal(msg.id)}
                          className="text-[var(--color-muted)] hover:text-[var(--color-danger)] flex items-center gap-1.5"
                        >
                          <XCircle className="w-3.5 h-3.5" /> Dismiss
                        </Button>
                      </div>
                    )}

                    {msg.appliedResult && (
                      <div className="text-xs text-[var(--color-ok)] flex items-center gap-1.5 pt-1">
                        <CheckCircle2 className="w-4 h-4" />
                        {msg.appliedResult.message}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>
          ))}
          <div ref={feedEndRef} />
          </>
        )}
      </div>

      {/* Input Area */}
      <div className="space-y-2">
        {/* Real-time Sensitivity Feedback */}
        {liveSensitivity && (
          <div className="flex items-center justify-between text-xs px-2 text-[var(--color-muted)]">
            <div className="flex items-center gap-1.5">
              {liveSensitivity.level === 'secret' ? (
                <>
                  <ShieldAlert className="w-3.5 h-3.5 text-[var(--color-danger)]" />
                  <span className="text-[var(--color-danger)] font-medium">
                    Secrets detected! Cloud transmission will be strictly blocked.
                  </span>
                </>
              ) : liveSensitivity.level === 'private' ? (
                <>
                  <Lock className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                  <span className="text-[var(--color-accent)] font-medium">
                    Private code/data detected.{' '}
                    {cloudConsent
                      ? 'Cloud permitted via explicit consent.'
                      : 'Will run locally on Ollama.'}
                  </span>
                </>
              ) : (
                <>
                  <ShieldCheck className="w-3.5 h-3.5 text-[var(--color-ok)]" />
                  <span className="text-[var(--color-ok)] font-medium">
                    Public content: eligible for local or free cloud routing.
                  </span>
                </>
              )}
            </div>
            {liveSensitivity.reasons.length > 0 && (
              <span className="truncate max-w-xs">{liveSensitivity.reasons[0]}</span>
            )}
          </div>
        )}

        {/* Input box and Send Button */}
        <div className="flex items-end gap-2.5">
          <textarea
            rows={1}
            value={promptInput}
            onChange={(e) => setPromptInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                handleSendMessage();
              }
            }}
            placeholder="Ask a question or enter 'Create idea: <title>' / 'Create project: <name>'..."
            disabled={submitting}
            className="flex-1 resize-none min-h-[44px] max-h-32 rounded-xl border border-[var(--color-rule-subtle)] focus:border-[var(--color-ink)] bg-[var(--color-surface)] px-3.5 py-2.5 text-sm text-[var(--color-ink)] placeholder:text-[var(--color-muted)] focus:outline-none"
          />
          <Button
            variant="accent"
            size="lg"
            onClick={() => handleSendMessage()}
            disabled={submitting || !promptInput.trim()}
            className="h-[44px] px-5 flex items-center gap-2 shrink-0"
          >
            {submitting ? (
              <RefreshCw className="w-4 h-4 animate-spin" />
            ) : (
              <Send className="w-4 h-4" />
            )}
            Send
          </Button>
        </div>
      </div>
    </div>
  );
}

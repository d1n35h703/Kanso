import { chromium } from 'playwright';
import path from 'path';

const BASE_URL = 'http://localhost:1420';
const ARTIFACTS_DIR = path.resolve('artifacts/qa/phase-5-audit');

const mockProjects = [
  {
    id: "proj-1",
    title: "Personal Desktop Hub",
    slug: "personal-desktop-hub",
    description: "Local-first dashboard for personal media, knowledge, and project intelligence.",
    problem_statement: "Scattered personal data across disconnected cloud services and local folders.",
    goals: "Unified desktop hub with ₹0 cloud budget, Arch Linux + Wayland optimization, and offline privacy.",
    category: "software",
    status: "current",
    priority: "high",
    start_date: "2026-11-01",
    target_date: "2026-12-01",
    completion_date: null,
    tech_stack: "Rust, Tauri 2, React 19, SQLite, TypeScript, Tailwind CSS 4",
    architecture_notes: "Local-first SQLite with strict read-only repository scanning and offline AI fallback.",
    documentation_url: "https://github.com/r3ge/personal-desktop-hub",
    is_favorite: true,
    progress_percentage: 85,
    tags: ["desktop", "tauri", "rust", "arch-linux"],
    created_at: "2026-11-01T00:00:00Z",
    updated_at: "2026-11-15T22:30:00Z",
  },
  {
    id: "proj-2",
    title: "Crypto Portfolio Tracker",
    slug: "crypto-portfolio-tracker",
    description: "Multi-exchange cryptocurrency tracking and portfolio performance dashboard.",
    problem_statement: "Lack of private, local portfolio tracking across decentralized wallets and CEXs.",
    goals: "Local-first alert engine with deterministic price calculations without paid APIs.",
    category: "software",
    status: "active",
    priority: "medium",
    start_date: "2026-10-15",
    target_date: "2026-12-15",
    completion_date: null,
    tech_stack: "Python, FastAPI, SQLite, WebSockets",
    architecture_notes: "Zero-cloud websocket ingest with local SQLite storage.",
    documentation_url: null,
    is_favorite: false,
    progress_percentage: 45,
    tags: ["crypto", "finance", "python"],
    created_at: "2026-10-15T00:00:00Z",
    updated_at: "2026-11-12T14:20:00Z",
  }
];

const mockProjectDetail1 = {
  project: mockProjects[0],
  milestones: [
    {
      id: "ms-1",
      project_id: "proj-1",
      title: "Phase 5 Release: Projects & Ideas Intelligence",
      description: "Local AI inference, repository scanner, overlap analysis, and workspace UI.",
      target_date: "2026-11-20",
      status: "in_progress",
      sort_order: 1,
      completed_at: null,
      progress_percentage: 85,
      created_at: "2026-11-01T00:00:00Z",
      updated_at: "2026-11-15T22:30:00Z",
    },
    {
      id: "ms-2",
      project_id: "proj-1",
      title: "Phase 4 Delivery: Telegram Ingestion & Sync Outbox",
      description: "Durable SQLite webhook capture, rate-limiting, and allowlist validation.",
      target_date: "2026-11-10",
      status: "completed",
      sort_order: 2,
      completed_at: "2026-11-10T18:00:00Z",
      progress_percentage: 100,
      created_at: "2026-10-20T00:00:00Z",
      updated_at: "2026-11-10T18:00:00Z",
    }
  ],
  tasks: [
    {
      id: "task-1",
      project_id: "proj-1",
      milestone_id: "ms-1",
      title: "Visual QA and Playwright Automation Suite",
      description: "Capture real full-screen visual evidence across all 8 workflow modules.",
      status: "in_progress",
      priority: "high",
      due_date: "2026-11-16",
      completed_at: null,
      notes: "Testing localhost connection handling and UI edge cases.",
      sort_order: 1,
      created_at: "2026-11-15T20:00:00Z",
      updated_at: "2026-11-15T22:30:00Z",
    },
    {
      id: "task-2",
      project_id: "proj-1",
      milestone_id: "ms-1",
      title: "Safe Read-Only Repository Scanner",
      description: "Implement local Git scanner avoiding shell execution or private credential leaks.",
      status: "completed",
      priority: "critical",
      due_date: "2026-11-12",
      completed_at: "2026-11-12T16:00:00Z",
      notes: "Audited with 100% passing tests.",
      sort_order: 2,
      created_at: "2026-11-05T00:00:00Z",
      updated_at: "2026-11-12T16:00:00Z",
    }
  ],
  notes: [],
  links: []
};

const mockProjectDetail2 = {
  project: mockProjects[1],
  milestones: [],
  tasks: [],
  notes: [],
  links: []
};

const mockComparisonResult = {
  project_a_id: "proj-1",
  project_a_title: "Personal Desktop Hub",
  project_b_id: "proj-2",
  project_b_title: "Crypto Portfolio Tracker",
  similarity_score: 0.32,
  shared_technologies: ["SQLite", "TypeScript", "Vite"],
  shared_capabilities: ["Local Storage", "Dashboard UI", "Offline Mode"],
  overlapping_keywords: ["dashboard", "portfolio", "local-first", "sqlite"],
  recommendation: "independent",
  reasoning: "Distinct product domains (personal intelligence hub vs. cryptocurrency market tracker). Maintain as independent projects with shared architectural patterns.",
};

async function runFocusedSuite() {
  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 2,
  });
  const page = await context.newPage();

  await page.addInitScript((data) => {
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, args = {}) => {
        console.log(`[MockIPC] Invoking ${cmd}`, args);
        switch (cmd) {
          case 'get_app_info':
            return { name: "Personal Desktop Hub", version: "0.5.0", target_os: "linux", environment: "Arch Linux / Wayland", timestamp: "" };
          case 'check_health':
            return { status: "healthy", db_connected: true, session_count: 14, message: "OK" };
          case 'get_database_status':
            return { path: "/mock.db", session_count: 14, event_count: 128, metadata: {} };
          case 'list_projects_cmd':
            return data.mockProjects;
          case 'list_ideas_cmd':
            return [];
          case 'list_repositories_cmd':
            return [{
              id: "repo-1",
              name: "dash_comb",
              repo_type: "local",
              local_path: "/home/r3ge/Projects/dash_comb",
              remote_url: null,
              default_branch: "main",
              current_branch: "main",
              last_commit_hash: "95ad762",
              detected_tech_stack: "Rust, TypeScript, React, Tauri",
              last_scanned_at: "2026-11-15T22:30:00Z",
            }];
          case 'get_project_cmd':
            if (args.id === 'proj-1') return data.mockProjectDetail1;
            return data.mockProjectDetail2;
          case 'compare_projects_cmd':
            return data.mockComparisonResult;
          case 'toggle_project_task_cmd':
            return { id: args.taskId, status: "completed" };
          default:
            return null;
        }
      }
    };
  }, { mockProjects, mockProjectDetail1, mockProjectDetail2, mockComparisonResult });

  await page.goto(`${BASE_URL}/#/projects`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(800);

  // 1. Capture Project Comparison Modal
  console.log('Capturing Project Comparison...');
  const compareBtn = page.locator('button[title="Compare Project"]').first();
  await compareBtn.click({ force: true });
  await page.waitForTimeout(800);

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '05-comparison', 'project-comparison-modal-open.png'),
  });

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '05-comparison', 'project-comparison-details.png'),
    clip: { x: 150, y: 100, width: 1140, height: 700 },
  });

  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);

  // 2. Capture Project Details Drawer
  console.log('Capturing Project Details Drawer...');
  // Click on the project card container
  const card = page.locator('div.cursor-pointer:has(h3:has-text("Personal Desktop Hub"))').first();
  await card.click();
  await page.waitForTimeout(800);

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-drawer-overview.png'),
  });

  // Scroll down to milestones & tasks
  const drawerBody = page.locator('div.overflow-y-auto').last();
  await drawerBody.evaluate(el => el.scrollTo(0, 500));
  await page.waitForTimeout(400);

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-milestones-tasks.png'),
  });

  // Toggle task
  const taskToggle = page.locator('button.cursor-pointer:has-text("Visual QA")').first();
  if (await taskToggle.isVisible()) {
    await taskToggle.click();
    await page.waitForTimeout(400);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-task-toggle.png'),
    });
  }

  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);

  // 3. Capture Repository Scanning Invalid Path State (08-runtime-errors)
  console.log('Capturing Repository Scanning Invalid Path State...');
  const reposTab = page.locator('button:has-text("Scanned Repositories")').first();
  if (await reposTab.isVisible()) {
    await reposTab.click();
    await page.waitForTimeout(500);
    const regBtn = page.locator('button:has-text("Register Repository"), button:has-text("Add Repository")').first();
    if (await regBtn.isVisible()) {
      await regBtn.click();
      await page.waitForTimeout(400);
      const nameInput = page.locator('input[placeholder*="Name" i]').first();
      const pathInput = page.locator('input[placeholder*="path" i]').first();
      if (await nameInput.isVisible()) await nameInput.fill('Invalid Path Test');
      if (await pathInput.isVisible()) await pathInput.fill('/nonexistent/path/outside/sandbox');
      await page.waitForTimeout(400);
      await page.screenshot({
        path: path.join(ARTIFACTS_DIR, '08-runtime-errors', 'repo-scan-invalid-directory-error.png'),
      });
      await page.keyboard.press('Escape');
    }
  }

  await browser.close();
  console.log('✅ Focused QA run completed successfully!');
}

runFocusedSuite().catch(err => {
  console.error('Focused QA run failed:', err);
  process.exit(1);
});

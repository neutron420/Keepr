"use client";

import { useCallback, useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import type { DashboardMetrics, Project, SecretSummary, VaultStatus } from "../types";
import {
  EChartsBenchmarkAreaChart,
  EChartsCacheTiersRadialChart,
  EChartsLatencyAreaChart,
} from "./VaultCharts";
import { SecretTable } from "./SecretTable";
import { ProjectsDataGrid } from "./ProjectsDataGrid";
import { KeeprPatternCard } from "./KeeprPatternCard";
import { KeeprButtonGroup } from "./KeeprButtonGroup";
import { SettingsPage, type SettingsTab } from "./SettingsPage";

import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb";
import { Card } from "@/components/ui/card";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarSeparator,
  SidebarTrigger,
} from "@/components/ui/sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";
import {
  ArchiveIcon,
  BarChart3Icon,
  CheckIcon,
  ChevronsUpDownIcon,
  CopyIcon,
  CreditCardIcon,
  FileTextIcon,
  FolderIcon,
  FolderPlus,
  HardDriveIcon,
  KeyRoundIcon,
  LayoutDashboardIcon,
  LockIcon,
  LogOutIcon,
  MoreHorizontalIcon,
  PlusIcon,
  SettingsIcon,
  ShieldCheckIcon,
  Trash2Icon,
  UserIcon,
} from "lucide-react";

export type DashboardSection = "overview" | "secrets" | "telemetry" | "settings";

interface NavItem {
  id: DashboardSection | "audit";
  label: string;
  icon: ReactNode;
  badge?: number;
}

interface DashboardShellProps {
  status: VaultStatus | null;
  projects: Project[];
  selectedProject: Project | null;
  activeEnv: string;
  secrets: SecretSummary[];
  metrics: DashboardMetrics | null;
  onSelectProject: (p: Project) => void;
  onSelectEnv: (env: string) => void;
  onNewProject: () => void;
  onDeleteProject: (name: string) => void;
  onAddSecret: () => void;
  onEditSecret: (s: SecretSummary) => void;
  onDeleteSecret: (key: string) => void;
  onImportEnv: () => void;
  onExportEnv: () => void;
  onSecretActivity: () => void;
  onRefreshStatus: () => void;
  onLock: () => void;
  onOpenAudit: () => void;
}

function BrandMark({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "flex size-6 shrink-0 items-center justify-center overflow-hidden rounded-md shadow-xs",
        className,
      )}
    >
      <img src="/logo.png" alt="Keepr Logo" className="size-full object-cover" />
    </span>
  );
}

function formatDuration(seconds: number) {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${s < 10 ? "0" : ""}${s}`;
}

function formatBytes(bytes: number) {
  if (bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

function WorkspaceSwitcher({
  status,
  projectsCount,
  onNewProject,
  onOpenAudit,
  onOpenSettings,
}: {
  status: VaultStatus | null;
  projectsCount: number;
  onNewProject: () => void;
  onOpenAudit: () => void;
  onOpenSettings: (tab?: SettingsTab) => void;
}) {
  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuButton
                size="lg"
                className="aria-expanded:bg-sidebar-accent aria-expanded:text-sidebar-accent-foreground"
              />
            }
          >
            <BrandMark className="size-8 rounded-lg" />
            <span className="grid min-w-0 flex-1 text-left leading-tight">
              <span className="truncate text-sm font-medium">Keepr Vault</span>
              <span className="text-sidebar-foreground/70 truncate text-xs">
                {projectsCount} {projectsCount === 1 ? "project" : "projects"} · Local-First
              </span>
            </span>
            <ChevronsUpDownIcon className="ml-auto opacity-60" aria-hidden="true" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            side="bottom"
            align="start"
            className="w-(--anchor-width) min-w-56"
          >
            <DropdownMenuGroup>
              <DropdownMenuLabel>Local Container</DropdownMenuLabel>
              <DropdownMenuItem onClick={() => onOpenSettings("architecture")}>
                <Avatar size="sm">
                  <AvatarImage src="/logo.png" alt="" />
                  <AvatarFallback>KP</AvatarFallback>
                </Avatar>
                <span className="truncate">
                  vault.devvault (Gen #{status?.generation ?? 1})
                </span>
                <CheckIcon className="ml-auto size-3.5" aria-hidden="true" />
              </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={onNewProject}>
                <PlusIcon aria-hidden="true" />
                New project
              </DropdownMenuItem>
              <DropdownMenuItem onClick={onOpenAudit}>
                <ShieldCheckIcon aria-hidden="true" />
                Integrity audit
              </DropdownMenuItem>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  );
}

function WorkspaceNav({
  activeSection,
  totalVariables,
  vaultGeneration,
  onSelectSection,
  onOpenAudit,
  onOpenSettings,
}: {
  activeSection: DashboardSection;
  totalVariables: number;
  vaultGeneration: number;
  onSelectSection: (section: DashboardSection) => void;
  onOpenAudit: () => void;
  onOpenSettings: (tab?: SettingsTab) => void;
}) {
  const navItems: NavItem[] = [
    {
      id: "overview",
      label: "Overview",
      icon: <LayoutDashboardIcon aria-hidden="true" />,
    },
    {
      id: "secrets",
      label: "Secrets",
      badge: totalVariables > 0 ? totalVariables : undefined,
      icon: <KeyRoundIcon aria-hidden="true" />,
    },
    {
      id: "telemetry",
      label: "Analytics",
      icon: <BarChart3Icon aria-hidden="true" />,
    },
    {
      id: "audit",
      label: "Integrity Audit",
      badge: vaultGeneration > 0 ? vaultGeneration : undefined,
      icon: <FileTextIcon aria-hidden="true" />,
    },
    {
      id: "settings",
      label: "Settings",
      icon: <SettingsIcon aria-hidden="true" />,
    },
  ];

  return (
    <SidebarGroup>
      <SidebarGroupLabel>Workspace</SidebarGroupLabel>
      <SidebarGroupContent>
        <SidebarMenu>
          {navItems.map((item) => {
            const isActive = item.id === activeSection;
            return (
              <SidebarMenuItem key={item.id}>
                <SidebarMenuButton
                  render={
                    <a
                      href="#"
                      onClick={(e) => {
                        e.preventDefault();
                        if (item.id === "audit") {
                          onOpenAudit();
                        } else if (item.id === "settings") {
                          onOpenSettings();
                        } else {
                          onSelectSection(item.id);
                        }
                      }}
                    />
                  }
                  isActive={isActive}
                >
                  {item.icon}
                  <span>{item.label}</span>
                </SidebarMenuButton>
                {item.badge !== undefined ? (
                  <SidebarMenuBadge>{item.badge}</SidebarMenuBadge>
                ) : null}
              </SidebarMenuItem>
            );
          })}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  );
}

function ProjectNav({
  projects,
  selectedProject,
  activeEnv,
  onSelectProject,
  onOpenProjectSecrets,
  onNewProject,
  onDeleteProject,
  onCopyCli,
}: {
  projects: Project[];
  selectedProject: Project | null;
  activeEnv: string;
  onSelectProject: (p: Project) => void;
  onOpenProjectSecrets: (p: Project) => void;
  onNewProject: () => void;
  onDeleteProject: (name: string) => void;
  onCopyCli: (projectName: string) => void;
}) {
  return (
    <SidebarGroup>
      <SidebarGroupLabel>Projects</SidebarGroupLabel>
      <SidebarGroupAction type="button" onClick={onNewProject}>
        <PlusIcon aria-hidden="true" />
        <span className="sr-only">New project</span>
      </SidebarGroupAction>
      <SidebarGroupContent>
        <SidebarMenu>
          {projects.length === 0 ? (
            <SidebarMenuItem>
              <SidebarMenuButton
                render={
                  <a
                    href="#"
                    onClick={(e) => {
                      e.preventDefault();
                      onNewProject();
                    }}
                  />
                }
              >
                <FolderPlus aria-hidden="true" />
                <span className="text-muted-foreground">Create first project</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ) : (
            projects.map((project) => (
              <SidebarMenuItem key={project.id}>
                <SidebarMenuButton
                  isActive={selectedProject?.id === project.id}
                  render={
                    <a
                      href="#"
                      onClick={(e) => {
                        e.preventDefault();
                        onSelectProject(project);
                      }}
                    />
                  }
                >
                  <FolderIcon aria-hidden="true" />
                  <span>{project.name}</span>
                </SidebarMenuButton>
                <DropdownMenu>
                  <DropdownMenuTrigger
                    render={
                      <SidebarMenuAction
                        type="button"
                        showOnHover
                        aria-label={`Actions for ${project.name}`}
                      />
                    }
                  >
                    <MoreHorizontalIcon aria-hidden="true" />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent side="right" align="start" sideOffset={8} className="min-w-52">
                    <DropdownMenuGroup>
                      <DropdownMenuItem onClick={() => onOpenProjectSecrets(project)}>
                        <KeyRoundIcon aria-hidden="true" />
                        Open secrets
                      </DropdownMenuItem>
                      <DropdownMenuItem onClick={() => onCopyCli(project.name)}>
                        <CopyIcon aria-hidden="true" />
                        Copy CLI
                        <DropdownMenuShortcut>{activeEnv}</DropdownMenuShortcut>
                      </DropdownMenuItem>
                    </DropdownMenuGroup>
                    <DropdownMenuSeparator />
                    <DropdownMenuGroup>
                      <DropdownMenuItem
                        variant="destructive"
                        onClick={() => onDeleteProject(project.name)}
                      >
                        <Trash2Icon aria-hidden="true" />
                        Delete project
                      </DropdownMenuItem>
                    </DropdownMenuGroup>
                  </DropdownMenuContent>
                </DropdownMenu>
              </SidebarMenuItem>
            ))
          )}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  );
}

function AccountMenu({
  status,
  projectsCount,
  secretsCount,
  onOpenAudit,
  onOpenSettings,
  onLock,
}: {
  status: VaultStatus | null;
  projectsCount: number;
  secretsCount: number;
  onOpenAudit: () => void;
  onOpenSettings: (tab?: SettingsTab) => void;
  onLock: () => void;
}) {
  const [timeLeft, setTimeLeft] = useState<number>(status?.auto_lock_seconds ?? 900);

  useEffect(() => {
    if (typeof status?.auto_lock_seconds === "number") {
      setTimeLeft(status.auto_lock_seconds);
    }
  }, [status?.auto_lock_seconds, projectsCount, secretsCount]);

  useEffect(() => {
    const timer = setInterval(() => {
      setTimeLeft((prev) => (prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  let profileLabel = "Local Container";
  try {
    const saved = localStorage.getItem("keepr_profile_email");
    if (saved && saved.trim()) profileLabel = saved.trim();
  } catch {
    // ignore storage errors
  }

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuButton
                size="lg"
                className="aria-expanded:bg-sidebar-accent aria-expanded:text-sidebar-accent-foreground"
              />
            }
          >
            <Avatar>
              <AvatarImage src="/logo.png" alt="" />
              <AvatarFallback>KP</AvatarFallback>
            </Avatar>
            <span className="grid min-w-0 flex-1 text-left leading-tight">
              <span className="truncate text-sm font-medium">{profileLabel}</span>
              <span className="text-sidebar-foreground/70 truncate font-mono text-xs">
                Auto-lock {formatDuration(timeLeft)}
              </span>
            </span>
            <MoreHorizontalIcon className="ml-auto opacity-60" aria-hidden="true" />
          </DropdownMenuTrigger>
          <DropdownMenuContent side="right" align="end" sideOffset={8} className="min-w-56">
            <DropdownMenuGroup>
              <DropdownMenuLabel>
                Keepr Vault · Gen #{status?.generation ?? 1}
              </DropdownMenuLabel>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={onOpenAudit}>
                <UserIcon aria-hidden="true" />
                Integrity Audit
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => onOpenSettings("backup")}>
                <CreditCardIcon aria-hidden="true" />
                Backup &amp; Recovery
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => onOpenSettings("security")}>
                <ShieldCheckIcon aria-hidden="true" />
                Password &amp; Security
              </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={onLock}>
                <LogOutIcon aria-hidden="true" />
                Lock Vault
                <DropdownMenuShortcut>Ctrl+L</DropdownMenuShortcut>
              </DropdownMenuItem>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  );
}

export function DashboardShell({
  status,
  projects,
  selectedProject,
  activeEnv,
  secrets,
  metrics,
  onSelectProject,
  onSelectEnv,
  onNewProject,
  onDeleteProject,
  onAddSecret,
  onEditSecret,
  onDeleteSecret,
  onImportEnv,
  onExportEnv,
  onSecretActivity,
  onRefreshStatus,
  onLock,
  onOpenAudit,
}: DashboardShellProps) {
  const [activeSection, setActiveSection] = useState<DashboardSection>("overview");
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("security");
  const [cliCopiedNotice, setCliCopiedNotice] = useState<string | null>(null);

  const handleOpenSettings = useCallback((tab?: SettingsTab) => {
    if (tab) {
      setSettingsTab(tab);
    }
    setActiveSection("settings");
  }, []);

  const handleOpenProjectSecrets = useCallback(
    (project: Project) => {
      onSelectProject(project);
      setActiveSection("secrets");
    },
    [onSelectProject]
  );

  const handleCopyCli = useCallback(
    async (projectName: string) => {
      const cmd = `vault run --project ${projectName} --env ${activeEnv} -- npm run dev`;
      await navigator.clipboard.writeText(cmd);
      setCliCopiedNotice(cmd);
      toast.success("CLI command copied to clipboard", { description: cmd });
      setTimeout(() => setCliCopiedNotice(null), 3000);
    },
    [activeEnv]
  );

  const totalSecrets = metrics?.total_secrets ?? 0;
  const totalVars = metrics?.total_variables ?? 0;
  const coveragePct = totalVars > 0 ? ((totalSecrets / totalVars) * 100).toFixed(1) : "0.0";
  const vaultGen = metrics?.vault_generation ?? status?.generation ?? 1;
  const containerSize = formatBytes(metrics?.vault_size_bytes ?? 0);

  const sectionLabel =
    activeSection === "overview"
      ? "Overview"
      : activeSection === "secrets"
        ? "Secrets"
        : activeSection === "telemetry"
          ? "Analytics"
          : "Settings";

  return (
    <TooltipProvider>
      <SidebarProvider className="relative h-dvh min-h-0 w-full overflow-hidden select-none">
        <Sidebar variant="inset" className="absolute h-full">
          <SidebarHeader>
            <WorkspaceSwitcher
              status={status}
              projectsCount={projects.length}
              onNewProject={onNewProject}
              onOpenAudit={onOpenAudit}
              onOpenSettings={handleOpenSettings}
            />
          </SidebarHeader>

          <SidebarContent role="navigation" aria-label="Workspace">
            <WorkspaceNav
              activeSection={activeSection}
              totalVariables={totalVars}
              vaultGeneration={vaultGen}
              onSelectSection={setActiveSection}
              onOpenAudit={onOpenAudit}
              onOpenSettings={handleOpenSettings}
            />
            <ProjectNav
              projects={projects}
              selectedProject={selectedProject}
              activeEnv={activeEnv}
              onSelectProject={handleOpenProjectSecrets}
              onOpenProjectSecrets={handleOpenProjectSecrets}
              onNewProject={onNewProject}
              onDeleteProject={onDeleteProject}
              onCopyCli={handleCopyCli}
            />
          </SidebarContent>

          <SidebarFooter>
            <SidebarSeparator className="mx-0" />
            <AccountMenu
              status={status}
              projectsCount={projects.length}
              secretsCount={secrets.length}
              onOpenAudit={onOpenAudit}
              onOpenSettings={handleOpenSettings}
              onLock={onLock}
            />
          </SidebarFooter>
        </Sidebar>

        <SidebarInset className="min-w-0 overflow-hidden">
          <header className="flex h-12 shrink-0 items-center gap-2 border-b px-4">
            <SidebarTrigger className="-ml-1" />
            <Breadcrumb className="min-w-0">
              <BreadcrumbList className="flex-nowrap">
                <BreadcrumbItem className="min-w-0">
                  <BreadcrumbLink
                    href="#"
                    className="truncate"
                    onClick={(e) => {
                      e.preventDefault();
                      setActiveSection("overview");
                    }}
                  >
                    Keepr Vault
                  </BreadcrumbLink>
                </BreadcrumbItem>
                <BreadcrumbSeparator />
                <BreadcrumbItem>
                  <BreadcrumbPage>{sectionLabel}</BreadcrumbPage>
                </BreadcrumbItem>
                {selectedProject && activeSection !== "telemetry" && activeSection !== "settings" ? (
                  <>
                    <BreadcrumbSeparator />
                    <BreadcrumbItem className="min-w-0">
                      <BreadcrumbPage className="truncate font-medium">
                        {selectedProject.name}
                      </BreadcrumbPage>
                    </BreadcrumbItem>
                  </>
                ) : null}
              </BreadcrumbList>
            </Breadcrumb>

            <div className="ml-auto flex items-center gap-2">
              {cliCopiedNotice ? (
                <span className="hidden rounded-full border border-emerald-200 bg-emerald-50 px-2.5 py-1 font-mono text-[11px] text-emerald-700 xl:inline-flex">
                  Copied: {cliCopiedNotice}
                </span>
              ) : null}
              <KeeprButtonGroup
                ariaLabel="Workspace sections"
                size="sm"
                className="hidden md:flex"
                items={[
                  {
                    id: "overview",
                    label: "Overview",
                    tooltip: "Projects DataGrid, analytics charts & quick metrics",
                    icon: <LayoutDashboardIcon aria-hidden="true" />,
                    pressed: activeSection === "overview",
                    onClick: () => setActiveSection("overview"),
                  },
                  {
                    id: "secrets",
                    label: "Secrets",
                    tooltip: "Inspect and manage variables for the selected project",
                    icon: <KeyRoundIcon aria-hidden="true" />,
                    pressed: activeSection === "secrets",
                    onClick: () => setActiveSection("secrets"),
                  },
                  {
                    id: "telemetry",
                    label: "Telemetry",
                    tooltip: "Live vault crypto latency and growth benchmarks",
                    icon: <BarChart3Icon aria-hidden="true" />,
                    pressed: activeSection === "telemetry",
                    onClick: () => setActiveSection("telemetry"),
                  },
                  {
                    id: "settings",
                    label: "Settings",
                    tooltip: "Security keys, Windows Hello biometrics & offline backups",
                    icon: <SettingsIcon aria-hidden="true" />,
                    pressed: activeSection === "settings",
                    onClick: () => handleOpenSettings(),
                  },
                ]}
              />
              <KeeprButtonGroup
                ariaLabel="Vault security actions"
                size="sm"
                items={[
                  {
                    id: "audit",
                    label: "Audit",
                    tooltip: "Verify DEVV framing, headers & AEAD integrity",
                    icon: <ShieldCheckIcon aria-hidden="true" />,
                    onClick: onOpenAudit,
                  },
                  {
                    id: "backup",
                    label: "Backup",
                    tooltip: "Manage password rotation, recovery keys & snapshots",
                    icon: <HardDriveIcon aria-hidden="true" />,
                    onClick: () => handleOpenSettings("backup"),
                  },
                  {
                    id: "lock",
                    label: "Lock",
                    tooltip: "Lock vault session immediately (Ctrl+L)",
                    icon: <LockIcon aria-hidden="true" />,
                    onClick: onLock,
                  },
                ]}
              />
            </div>
          </header>

          <div className="flex-1 overflow-auto p-4">
            {(activeSection === "overview" || activeSection === "telemetry") && (
              <>
                <div className="grid gap-3 sm:grid-cols-3">
                  <KeeprPatternCard
                    className="shadow-xs"
                    contentClassName="gap-2.5 p-5"
                    badgeIcon={<KeyRoundIcon aria-hidden="true" />}
                    badgeLabel="Sealed Secrets"
                    title={String(totalSecrets)}
                    description="Encrypted keys protected across active environments."
                  />
                  <KeeprPatternCard
                    className="shadow-xs"
                    contentClassName="gap-2.5 p-5"
                    badgeIcon={<ShieldCheckIcon aria-hidden="true" />}
                    badgeLabel="Encryption Coverage"
                    title={`${coveragePct}%`}
                    description="Sealed offline with XChaCha20-Poly1305 AEAD."
                  />
                  <KeeprPatternCard
                    className="shadow-xs"
                    contentClassName="gap-2.5 p-5"
                    badgeIcon={<ArchiveIcon aria-hidden="true" />}
                    badgeLabel="Container Revision"
                    title={`Gen #${vaultGen} (${containerSize})`}
                    description="Current vault revision and encrypted payload size."
                  />
                </div>

                <div className="mt-3 grid gap-3 lg:grid-cols-3">
                  <Card size="sm" className="h-[272px] py-0 overflow-hidden">
                    <EChartsLatencyAreaChart metrics={metrics} />
                  </Card>
                  <Card size="sm" className="h-[272px] py-0 overflow-hidden">
                    <EChartsCacheTiersRadialChart metrics={metrics} />
                  </Card>
                  <Card size="sm" className="h-[272px] py-0 overflow-hidden">
                    <EChartsBenchmarkAreaChart metrics={metrics} />
                  </Card>
                </div>

                {activeSection === "overview" && (
                  <div className="mt-3">
                    <ProjectsDataGrid
                      projects={projects}
                      selectedProject={selectedProject}
                      onSelectProject={onSelectProject}
                      onOpenProjectSecrets={handleOpenProjectSecrets}
                      onNewProject={onNewProject}
                      onDeleteProject={onDeleteProject}
                    />
                  </div>
                )}
              </>
            )}

            {activeSection === "settings" && (
              <SettingsPage
                status={status}
                metrics={metrics}
                activeTab={settingsTab}
                onTabChange={setSettingsTab}
                onRefreshStatus={onRefreshStatus}
                onOpenAudit={onOpenAudit}
                onLock={onLock}
              />
            )}

            {activeSection !== "telemetry" && activeSection !== "settings" && (
              <Card
                size="sm"
                className={cn(
                  "overflow-hidden py-0",
                  activeSection === "overview" ? "mt-3" : "min-h-full",
                )}
              >
                {selectedProject ? (
                  <SecretTable
                    project={selectedProject}
                    secrets={secrets}
                    activeEnv={activeEnv}
                    onSelectEnv={onSelectEnv}
                    onAddSecret={onAddSecret}
                    onEditSecret={onEditSecret}
                    onDeleteSecret={onDeleteSecret}
                    onImportEnv={onImportEnv}
                    onExportEnv={onExportEnv}
                    onSecretActivity={onSecretActivity}
                  />
                ) : (
                  <div className="flex items-center justify-center p-6">
                    <KeeprPatternCard
                      className="max-w-sm shadow-sm"
                      badgeIcon={<FolderPlus aria-hidden="true" />}
                      badgeLabel="Workspace"
                      title="No Projects Found"
                      description="Create your first project to organize environment variables and developer secrets."
                      ctaLabel="Create Project"
                      onCtaClick={onNewProject}
                    />
                  </div>
                )}
              </Card>
            )}
          </div>
        </SidebarInset>
      </SidebarProvider>
    </TooltipProvider>
  );
}

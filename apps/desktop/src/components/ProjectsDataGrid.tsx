"use client";

import { useEffect, useMemo, useState } from "react";
import { useCopyToClipboard } from "@/hooks/use-copy-to-clipboard";
import { Badge } from "@/components/reui/badge";
import {
  DataGrid,
  DataGridContainer,
  dataGridFeatures,
  type DataGridFeatures,
} from "@/components/reui/data-grid/data-grid";
import { DataGridColumnHeader } from "@/components/reui/data-grid/data-grid-column-header";
import { DataGridPagination } from "@/components/reui/data-grid/data-grid-pagination";
import { DataGridScrollArea } from "@/components/reui/data-grid/data-grid-scroll-area";
import {
  DataGridTable,
  DataGridTableRowSelect,
  DataGridTableRowSelectAll,
} from "@/components/reui/data-grid/data-grid-table";
import {
  ColumnDef,
  PaginationState,
  Row,
  SortingState,
  useTable,
} from "@tanstack/react-table";
import { toast } from "sonner";

import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardFooter,
  CardHeader,
} from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupInput,
} from "@/components/ui/input-group";
import { Label } from "@/components/ui/label";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import {
  CopyIcon,
  FolderPlusIcon,
  Filter,
  KeyRoundIcon,
  MoreHorizontalIcon,
  SearchIcon,
  TerminalIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react";
import type { Project } from "../types";

export type ProjectTier = "Production" | "Staging" | "Development" | "Empty";

interface ProjectGridRow extends Project {
  tier: ProjectTier;
  formattedUpdated: string;
  cliCommand: string;
  envSummary: string;
}

interface ProjectsDataGridProps {
  projects: Project[];
  selectedProject: Project | null;
  onSelectProject: (project: Project) => void;
  onOpenProjectSecrets: (project: Project) => void;
  onNewProject: () => void;
  onDeleteProject: (name: string) => void;
}

const AVATAR_TONES = [
  "bg-blue-50 text-blue-700 border-blue-200/80",
  "bg-emerald-50 text-emerald-700 border-emerald-200/80",
  "bg-amber-50 text-amber-700 border-amber-200/80",
  "bg-violet-50 text-violet-700 border-violet-200/80",
  "bg-sky-50 text-sky-700 border-sky-200/80",
  "bg-rose-50 text-rose-700 border-rose-200/80",
];

function getProjectInitials(name: string): string {
  const parts = name
    .split(/[-_\s.]+/)
    .map((p) => p.trim())
    .filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase();
}

function getToneClass(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = (hash * 31 + name.charCodeAt(i)) >>> 0;
  }
  return AVATAR_TONES[hash % AVATAR_TONES.length];
}

function getPopulatedEnvironments(project: Project): string[] {
  if (!project.env_counts) return project.environments;
  const active = project.environments.filter(
    (env) => (project.env_counts?.[env] ?? 0) > 0
  );
  return active.length > 0 ? active : project.environments;
}

function getProjectTier(project: Project): ProjectTier {
  if (project.secret_count === 0) return "Empty";
  const activeEnvs = getPopulatedEnvironments(project);
  if (activeEnvs.includes("production")) return "Production";
  if (activeEnvs.includes("staging")) return "Staging";
  return "Development";
}

function formatEpochDate(epochSecs: number): string {
  if (!epochSecs) return " - ";
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(new Date(epochSecs * 1000));
}

function ActionsCell({
  row,
  onOpenProjectSecrets,
  onDeleteProject,
}: {
  row: Row<DataGridFeatures, ProjectGridRow>;
  onOpenProjectSecrets: (project: Project) => void;
  onDeleteProject: (name: string) => void;
}) {
  const { copyToClipboard } = useCopyToClipboard();

  const handleCopyId = () => {
    copyToClipboard(row.original.id);
    toast.success("Project ID copied to clipboard", {
      description: `${row.original.name} (${row.original.id})`,
    });
  };

  const handleCopyCli = () => {
    copyToClipboard(row.original.cliCommand);
    toast.success("CLI command copied to clipboard", {
      description: row.original.cliCommand,
    });
  };

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            type="button"
            className="size-7"
            size="icon"
            variant="ghost"
            onPointerDown={(e) => e.stopPropagation()}
            onMouseDown={(e) => e.stopPropagation()}
            onClick={(e) => e.stopPropagation()}
            aria-label={`Actions for ${row.original.name}`}
          >
            <MoreHorizontalIcon aria-hidden="true" />
          </Button>
        }
      />
      <DropdownMenuContent side="bottom" align="end" sideOffset={6} className="min-w-48">
        <DropdownMenuItem onClick={() => onOpenProjectSecrets(row.original)}>
          <KeyRoundIcon aria-hidden="true" />
          Open Secrets
        </DropdownMenuItem>
        <DropdownMenuItem onClick={handleCopyCli}>
          <TerminalIcon aria-hidden="true" />
          Copy CLI Run
        </DropdownMenuItem>
        <DropdownMenuItem onClick={handleCopyId}>
          <CopyIcon aria-hidden="true" />
          Copy ID
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          variant="destructive"
          onClick={() => onDeleteProject(row.original.name)}
        >
          <Trash2Icon aria-hidden="true" />
          Delete
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function ProjectsDataGrid({
  projects,
  selectedProject,
  onSelectProject,
  onOpenProjectSecrets,
  onNewProject,
  onDeleteProject,
}: ProjectsDataGridProps) {
  const [pagination, setPagination] = useState<PaginationState>({
    pageIndex: 0,
    pageSize: 5,
  });
  const [sorting, setSorting] = useState<SortingState>([
    { id: "updated_at", desc: true },
  ]);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedTiers, setSelectedTiers] = useState<string[]>([]);

  const rows = useMemo<ProjectGridRow[]>(() => {
    return projects.map((project) => {
      const populated = getPopulatedEnvironments(project);
      const targetEnv = populated.includes("production")
        ? "production"
        : populated[0] || "development";
      return {
        ...project,
        tier: getProjectTier(project),
        formattedUpdated: formatEpochDate(project.updated_at),
        cliCommand: `vault run --project ${project.name} --env ${targetEnv} --`,
        envSummary: populated.join(", "),
      };
    });
  }, [projects]);

  const filteredData = useMemo(() => {
    const searchLower = searchQuery.trim().toLowerCase();
    return rows.filter((item) => {
      const matchesTier =
        !selectedTiers.length || selectedTiers.includes(item.tier);
      const matchesSearch =
        !searchLower ||
        [
          item.name,
          item.id,
          item.description ?? "",
          item.envSummary,
          item.tier,
          String(item.secret_count),
        ]
          .join(" ")
          .toLowerCase()
          .includes(searchLower);
      return matchesTier && matchesSearch;
    });
  }, [rows, searchQuery, selectedTiers]);

  useEffect(() => {
    setPagination((prev) => ({ ...prev, pageIndex: 0 }));
  }, [searchQuery, selectedTiers]);

  const tierCounts = useMemo(() => {
    return rows.reduce(
      (acc, item) => {
        acc[item.tier] = (acc[item.tier] || 0) + 1;
        return acc;
      },
      {} as Record<string, number>
    );
  }, [rows]);

  const handleTierChange = (checked: boolean, value: string) => {
    setSelectedTiers((prev) =>
      checked ? [...prev, value] : prev.filter((v) => v !== value)
    );
  };

  const selectedProjectId = selectedProject?.id ?? null;

  const columns = useMemo<ColumnDef<DataGridFeatures, ProjectGridRow>[]>(
    () => [
      {
        accessorKey: "id",
        id: "id",
        header: () => <DataGridTableRowSelectAll />,
        cell: ({ row }) => <DataGridTableRowSelect row={row} />,
        enableSorting: false,
        size: 35,
        meta: {
          headerClassName: "",
          cellClassName: "",
        },
        enableResizing: false,
      },
      {
        accessorKey: "name",
        id: "name",
        header: ({ column }) => (
          <DataGridColumnHeader
            title="Project"
            visibility={true}
            column={column}
          />
        ),
        cell: ({ row }) => {
          const isCurrent = row.original.id === selectedProjectId;
          return (
            <div className="flex items-center gap-3 min-w-0">
              <Avatar className="size-8 rounded-lg">
                <AvatarFallback
                  className={`rounded-lg border text-xs font-semibold ${getToneClass(
                    row.original.name
                  )}`}
                >
                  {getProjectInitials(row.original.name)}
                </AvatarFallback>
              </Avatar>
              <div className="min-w-0 space-y-px">
                <div className="flex items-center gap-1.5">
                  <span className="text-foreground font-medium truncate">
                    {row.original.name}
                  </span>
                  {isCurrent && (
                    <Badge size="xs" variant="primary-light">
                      Active
                    </Badge>
                  )}
                </div>
                <div className="text-muted-foreground text-xs truncate">
                  {row.original.description || row.original.id}
                </div>
              </div>
            </div>
          );
        },
        size: 220,
        meta: {
          autoSize: true,
        },
        enableSorting: true,
        enableHiding: false,
        enableResizing: true,
      },
      {
        accessorKey: "envSummary",
        id: "envSummary",
        header: ({ column }) => (
          <DataGridColumnHeader
            title="Environments"
            visibility={true}
            column={column}
          />
        ),
        cell: ({ row }) => {
          const activeEnvs = getPopulatedEnvironments(row.original);
          return (
            <div className="flex flex-wrap items-center gap-1">
              {activeEnvs.map((env) => {
                const count = row.original.env_counts?.[env];
                return (
                  <Badge key={env} size="xs" variant="outline">
                    {env}
                    {typeof count === "number" && count > 0 ? ` · ${count}` : ""}
                  </Badge>
                );
              })}
            </div>
          );
        },
        size: 195,
        meta: {
          headerClassName: "",
          cellClassName: "text-start",
        },
        enableSorting: true,
        enableHiding: true,
        enableResizing: true,
      },
      {
        accessorKey: "secret_count",
        id: "secret_count",
        header: ({ column }) => (
          <DataGridColumnHeader
            title="Secrets"
            visibility={true}
            column={column}
          />
        ),
        cell: ({ row }) => {
          const count = row.original.secret_count;
          return (
            <div className="text-foreground font-medium tabular-nums">
              {count} {count === 1 ? "key" : "keys"}
            </div>
          );
        },
        size: 90,
        enableSorting: true,
        enableHiding: true,
        enableResizing: true,
      },
      {
        accessorKey: "updated_at",
        id: "updated_at",
        header: ({ column }) => (
          <DataGridColumnHeader
            title="Updated"
            visibility={true}
            column={column}
          />
        ),
        cell: ({ row }) => {
          return (
            <div className="text-foreground font-medium">
              {row.original.formattedUpdated}
            </div>
          );
        },
        size: 112,
        enableSorting: true,
        enableHiding: true,
        enableResizing: true,
      },
      {
        accessorKey: "tier",
        id: "tier",
        header: ({ column }) => (
          <DataGridColumnHeader
            title="Status"
            visibility={true}
            column={column}
          />
        ),
        cell: ({ row }) => {
          const tier = row.original.tier;
          if (tier === "Production") {
            return <Badge variant="success-outline">Production</Badge>;
          }
          if (tier === "Staging") {
            return <Badge variant="info-outline">Staging</Badge>;
          }
          if (tier === "Development") {
            return <Badge variant="warning-outline">Development</Badge>;
          }
          return <Badge variant="destructive-outline">Empty</Badge>;
        },
        size: 108,
        enableSorting: true,
        enableHiding: true,
        enableResizing: true,
      },
      {
        id: "actions",
        header: "",
        cell: ({ row }) => (
          <ActionsCell
            row={row}
            onOpenProjectSecrets={onOpenProjectSecrets}
            onDeleteProject={onDeleteProject}
          />
        ),
        size: 52,
        meta: {
          cellClassName: "text-center",
        },
        enableSorting: false,
        enableHiding: false,
        enableResizing: false,
      },
    ],
    [selectedProjectId, onOpenProjectSecrets, onDeleteProject]
  );

  const [columnOrder, setColumnOrder] = useState<string[]>([
    "id",
    "name",
    "envSummary",
    "secret_count",
    "updated_at",
    "tier",
    "actions",
  ]);

  const table = useTable({
    features: dataGridFeatures,
    columns,
    data: filteredData,
    pageCount: Math.max(
      1,
      Math.ceil((filteredData?.length || 0) / pagination.pageSize)
    ),
    getRowId: (row: ProjectGridRow) => row.id,
    initialState: {
      columnPinning: {
        start: [],
        end: ["actions"],
      },
    },
    state: {
      pagination,
      sorting,
      columnOrder,
    },
    onColumnOrderChange: setColumnOrder,
    onPaginationChange: setPagination,
    onSortingChange: setSorting,
  });

  return (
    <DataGrid
      table={table}
      recordCount={filteredData?.length || 0}
      onRowClick={(row) => onSelectProject(row)}
      emptyMessage={
        projects.length === 0
          ? "No projects in this vault yet. Click Add project to create one."
          : "No projects match the current search or filter."
      }
      tableLayout={{
        columnsPinnable: true,
        columnsResizable: true,
        columnsMovable: true,
        columnsVisibility: true,
      }}
    >
      <Card className="w-full gap-3 py-0">
        <CardHeader className="flex flex-row items-center justify-between px-3.5 py-2">
          <div className="flex items-center gap-2.5">
            <InputGroup className="w-56">
              <InputGroupAddon align="inline-start">
                <SearchIcon />
              </InputGroupAddon>

              <InputGroupInput
                placeholder="Search projects..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
              />

              {searchQuery.length > 0 && (
                <InputGroupAddon align="inline-end">
                  <InputGroupButton
                    aria-label="Clear search"
                    title="Clear search"
                    size="icon-xs"
                    onClick={() => setSearchQuery("")}
                  >
                    <XIcon />
                  </InputGroupButton>
                </InputGroupAddon>
              )}
            </InputGroup>
            <Popover>
              <PopoverTrigger
                render={
                  <Button variant="outline">
                    <Filter />
                    Status
                    {selectedTiers.length > 0 && (
                      <Badge size="sm" variant="info-outline">
                        {selectedTiers.length}
                      </Badge>
                    )}
                  </Button>
                }
              />
              <PopoverContent className="w-44" align="start">
                <div className="space-y-3">
                  <div className="text-muted-foreground text-xs font-medium">
                    Filters
                  </div>
                  <div className="space-y-3">
                    {Object.keys(tierCounts).map((tier) => (
                      <div key={tier} className="flex items-center gap-2.5">
                        <Checkbox
                          id={`tier-${tier}`}
                          checked={selectedTiers.includes(tier)}
                          onCheckedChange={(checked) =>
                            handleTierChange(checked === true, tier)
                          }
                        />
                        <Label
                          htmlFor={`tier-${tier}`}
                          className="flex grow items-center justify-between gap-1.5 font-normal"
                        >
                          {tier}
                          <span className="text-muted-foreground">
                            {tierCounts[tier]}
                          </span>
                        </Label>
                      </div>
                    ))}
                    {Object.keys(tierCounts).length === 0 && (
                      <div className="text-muted-foreground text-xs">
                        No projects yet
                      </div>
                    )}
                  </div>
                </div>
              </PopoverContent>
            </Popover>
          </div>
          <CardAction>
            <Button onClick={onNewProject}>
              <FolderPlusIcon />
              Add project
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent className="p-0">
          <Card className="p-0">
            <DataGridContainer>
              <DataGridScrollArea>
                <DataGridTable />
              </DataGridScrollArea>
            </DataGridContainer>
          </Card>
        </CardContent>
        <CardFooter className="border-none bg-transparent! px-3.5 py-2">
          <DataGridPagination />
        </CardFooter>
      </Card>
    </DataGrid>
  );
}

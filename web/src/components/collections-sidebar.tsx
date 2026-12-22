import { Button } from "@/components/ui/button";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
  SidebarMenuSub,
  SidebarRail,
  useSidebar,
} from "@/components/ui/sidebar";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import {
  ChevronRight,
  ChevronsDownUp,
  ChevronsUpDown,
  LocateFixed,
  Plus,
} from "lucide-react";
import { useEffect, useState } from "react";
import type { ApiCollectionNodeResponse } from "@/lib/models/collections";
import { useCollectionTree } from "@/lib/queries/collections";
import { useShortcuts } from "@/lib/shortcuts/use-shortcuts";
import { toast } from "sonner";
import { CollectionModal } from "./collection-modal";

type ExpansionCommand = {
  expanded: boolean;
  focusId: string | null;
  revision: number;
};

const hasDescendant = (node: ApiCollectionNodeResponse, id: string): boolean =>
  node.children.some((child) => child.id === id || hasDescendant(child, id));

export const CollectionsSidebar = () => {
  const { data: tree = [], isLoading, error } = useCollectionTree();
  const [modalOpened, setModalOpened] = useState(false);
  const [expansionCommand, setExpansionCommand] = useState<ExpansionCommand>({
    expanded: true,
    focusId: null,
    revision: 0,
  });

  useEffect(() => {
    if (!error) return;
    toast.error("Failed to load collections", {
      description: error.message,
    });
  }, [error]);

  useShortcuts({
    name: "root",
    enabled: true,
    keys: (key) => {
      if (key === "shift+N") {
        setModalOpened(true);
        return true;
      }
      return false;
    },
  });

  const navigate = useNavigate();
  const { location } = useRouterState();
  const { isMobile, setOpenMobile } = useSidebar();

  const activeId = location.pathname.startsWith("/collections/")
    ? location.pathname.split("/")[2]
    : null;

  const handleSelect = (id: string) => {
    void navigate({
      to: "/collections/$collectionId",
      params: { collectionId: id },
    });
    if (isMobile) setOpenMobile(false);
  };

  return (
    <>
      <Sidebar collapsible="offcanvas">
        <SidebarHeader className="flex-row items-center justify-between border-b">
          <p className="text-sm font-medium">Collections</p>
          <div className="flex items-center">
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() =>
                setExpansionCommand((command) => ({
                  expanded: false,
                  focusId: null,
                  revision: command.revision + 1,
                }))
              }
              title="Collapse all collections"
              aria-label="Collapse all collections"
            >
              <ChevronsDownUp size={14} />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() =>
                setExpansionCommand((command) => ({
                  expanded: true,
                  focusId: null,
                  revision: command.revision + 1,
                }))
              }
              title="Expand all collections"
              aria-label="Expand all collections"
            >
              <ChevronsUpDown size={14} />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              disabled={!activeId}
              onClick={() =>
                setExpansionCommand((command) => ({
                  expanded: false,
                  focusId: activeId,
                  revision: command.revision + 1,
                }))
              }
              title="Focus current collection"
              aria-label="Focus current collection"
            >
              <LocateFixed size={14} />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setModalOpened(true)}
              title="Add collection (Shift+N)"
            >
              <Plus size={14} />
            </Button>
          </div>
        </SidebarHeader>

        <SidebarContent>
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarMenu>
                {isLoading && <SidebarMenuSkeleton />}
                {tree.map((node) => (
                  <CollectionNavItem
                    key={`${node.id}-${expansionCommand.revision}`}
                    node={node}
                    activeId={activeId}
                    onSelect={handleSelect}
                    expansionCommand={expansionCommand}
                  />
                ))}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        </SidebarContent>
        <SidebarRail />
      </Sidebar>

      <CollectionModal
        opened={modalOpened}
        onClose={() => setModalOpened(false)}
      />
    </>
  );
};

const CollectionNavItem = ({
  node,
  activeId,
  onSelect,
  expansionCommand,
}: {
  node: ApiCollectionNodeResponse;
  activeId: string | null;
  onSelect: (id: string) => void;
  expansionCommand: ExpansionCommand;
}) => {
  const active = activeId === node.id;
  const hasChildren = node.children.length > 0;
  const [open, setOpen] = useState(
    expansionCommand.focusId
      ? hasDescendant(node, expansionCommand.focusId)
      : expansionCommand.expanded,
  );

  const collectionButton = (
    <SidebarMenuButton
      isActive={active}
      onClick={() => onSelect(node.id)}
      tooltip={node.name}
    >
      <span>{node.name}</span>
    </SidebarMenuButton>
  );

  if (!hasChildren) {
    return <SidebarMenuItem>{collectionButton}</SidebarMenuItem>;
  }

  return (
    <SidebarMenuItem>
      <Collapsible
        open={open}
        onOpenChange={setOpen}
        className="group/collapsible"
      >
        {collectionButton}
        <CollapsibleTrigger
          render={
            <SidebarMenuAction aria-label={`Toggle ${node.name} children`} />
          }
        >
          <ChevronRight className="transition-transform group-data-open/collapsible:rotate-90" />
        </CollapsibleTrigger>
        <CollapsibleContent>
          <SidebarGroup className="p-0">
            <SidebarGroupContent>
              <SidebarMenuSub>
                {node.children.map((child) => (
                  <CollectionNavItem
                    key={`${child.id}-${expansionCommand.revision}`}
                    node={child}
                    activeId={activeId}
                    onSelect={onSelect}
                    expansionCommand={expansionCommand}
                  />
                ))}
              </SidebarMenuSub>
            </SidebarGroupContent>
          </SidebarGroup>
        </CollapsibleContent>
      </Collapsible>
    </SidebarMenuItem>
  );
};

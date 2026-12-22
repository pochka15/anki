import { Toaster } from "sonner";
import { TanStackDevtools } from "@tanstack/react-devtools";
import { type QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ReactQueryDevtools } from "@tanstack/react-query-devtools";
import { createRootRouteWithContext, Outlet } from "@tanstack/react-router";
import { TanStackRouterDevtoolsPanel } from "@tanstack/react-router-devtools";
import { TooltipProvider } from "@/components/ui/tooltip";
import { TopNav } from "@/components/top-nav";
import { CollectionsSidebar } from "@/components/collections-sidebar";
import {
  SidebarInset,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar";
import { ShortcutsProvider } from "@/lib/shortcuts/shortcuts-provider";
import { tw } from "@/lib/utils";

const mobileSidebarTriggerStyles = tw`
  fixed top-2 left-2 z-20 md:hidden
`;

interface RouterContext {
  queryClient: QueryClient;
}

const RootComponent = () => {
  const { queryClient } = Route.useRouteContext();
  return (
    <QueryClientProvider client={queryClient}>
      <TooltipProvider>
        <ShortcutsProvider>
          <SidebarProvider>
            <CollectionsSidebar />
            <SidebarInset className="min-w-0">
              <SidebarTrigger className={mobileSidebarTriggerStyles} />
              <TopNav />
              <Outlet />
            </SidebarInset>
          </SidebarProvider>
        </ShortcutsProvider>
      </TooltipProvider>
      <Toaster />
      <ReactQueryDevtools />
      <TanStackDevtools
        config={{ position: "bottom-right" }}
        plugins={[
          {
            name: "TanStack Router",
            render: <TanStackRouterDevtoolsPanel />,
          },
        ]}
      />
    </QueryClientProvider>
  );
};

export const Route = createRootRouteWithContext<RouterContext>()({
  component: RootComponent,
});

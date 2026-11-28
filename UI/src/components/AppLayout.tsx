import { Collapsible } from "@base-ui/react/collapsible";
import { NavLink, Outlet, useMatch } from "react-router";
import { ChevronDown, CircuitBoard, LayoutDashboard, Moon, Radar, Sun, Terminal } from "lucide-react";

import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarFooter,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar";

import { Separator } from "@/components/ui/separator";
import { Button } from "@/components/ui/button";
import { useTheme } from "@/components/theme-provider";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useModuleFront } from "@/lib/Modulefront";

/** Persistent desktop shell; route content owns its own hardware subscriptions. */
export function AppLayout() {
  const dashboardActive = !!useMatch("/");
  const lidarActive = !!useMatch("/lidar");
  const logsActive = !!useMatch("/logs");
  const connectionStatus = useModuleFront((state) => state.PortStat);

  const { resolvedTheme, setTheme } = useTheme();

  return (
    <TooltipProvider>
      <SidebarProvider>
        <Sidebar collapsible="icon" className="workspace-sidebar">
          <SidebarHeader className="px-3 py-6">
            <SidebarMenu>
              <SidebarMenuItem>
                <SidebarMenuButton size="lg" render={<NavLink to="/" />}>
                  <CircuitBoard className="size-7 text-foreground" strokeWidth={1.5} />
                  <span className="flex flex-col gap-0.5">
                    <span className="font-heading text-xl font-medium tracking-tight">Pinora<span className="text-primary">.</span></span>
                    <span className="text-[9px] font-medium uppercase tracking-[0.2em] text-muted-foreground">Device workspace</span>
                  </span>
                </SidebarMenuButton>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarHeader>
          <SidebarContent>
            <SidebarGroup className="px-3 py-5">
              <SidebarGroupLabel className="mb-2 text-[9px] uppercase tracking-[0.18em]">Workspace</SidebarGroupLabel>
              <SidebarMenu>
                <SidebarMenuItem>
                  <SidebarMenuButton isActive={dashboardActive} tooltip="Dashboard" render={<NavLink to="/" end />}>
                    <LayoutDashboard /><span>Dashboard</span>
                  </SidebarMenuButton>
                </SidebarMenuItem>
                <SidebarMenuItem>
                  <SidebarMenuButton isActive={logsActive} tooltip="Logs" render={<NavLink to="/logs" />}>
                    <Terminal /><span>Logs</span>
                  </SidebarMenuButton>
                </SidebarMenuItem>
                <SidebarMenuItem>
                  <Collapsible.Root defaultOpen>
                    <Collapsible.Trigger render={<SidebarMenuButton tooltip="Modules" isActive={lidarActive} />}>
                      <CircuitBoard /><span>Modules</span><ChevronDown className="ml-auto transition-transform in-aria-expanded:rotate-180" />
                    </Collapsible.Trigger>
                    <Collapsible.Panel>
                      <SidebarMenu className="mt-1 pl-3 group-data-[collapsible=icon]:pl-0">
                        <SidebarMenuItem>
                          <SidebarMenuButton isActive={lidarActive} tooltip="LiDAR" render={<NavLink to="/lidar" />}>
                            <Radar /><span>LiDAR</span>
                          </SidebarMenuButton>
                        </SidebarMenuItem>
                      </SidebarMenu>
                    </Collapsible.Panel>
                  </Collapsible.Root>
                </SidebarMenuItem>
              </SidebarMenu>
            </SidebarGroup>
          </SidebarContent>
          <SidebarFooter className="p-4 group-data-[collapsible=icon]:hidden">
            <div className="rounded-xl border border-sidebar-border bg-card p-3 text-card-foreground">
              <div className="flex items-center gap-2 text-xs font-medium">
                <span className={`size-1.5 rounded-full ${connectionStatus === "Connected" ? "bg-success" : "bg-muted-foreground"}`} />
                {connectionStatus}
              </div>
              <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">Your hardware. One workspace.</p>
            </div>
          </SidebarFooter>
        </Sidebar>
        <SidebarInset className="min-w-0">
          <header className="flex h-16 shrink-0 items-center gap-3 border-b border-border/40 bg-background/70 px-4 md:px-8">
            <SidebarTrigger />
            <Separator orientation="vertical" className="h-4 self-center!" />
            <span className="hidden text-xs text-muted-foreground sm:inline">Workspace</span>
            <span className="hidden text-xs text-muted-foreground/50 sm:inline">/</span>
            <span className="text-xs font-medium">{lidarActive ? "LiDAR" : logsActive ? "Logs" : "Overview"}</span>
            <Button
              className="ml-auto rounded-full border border-border bg-card"
              variant="ghost"
              size="icon"
              aria-label={resolvedTheme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
              onClick={() => setTheme(resolvedTheme === "dark" ? "light" : "dark")}>
              {resolvedTheme === "dark" ? <Sun /> : <Moon />}
            </Button>
          </header>
          <div className="mx-auto w-full max-w-[1600px] space-y-7 p-4 md:p-6 lg:p-8 xl:p-10">
            <Outlet />
          </div>
        </SidebarInset>
      </SidebarProvider>
    </TooltipProvider>
  );
}

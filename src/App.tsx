import type { ComponentType } from "react";
import { useCallback, useRef, useState } from "react";
import { Card, CardBody, Tab, Tabs } from "@heroui/react";
import "./tailwind.css";
import "./App.css";
import ReminderWindow from "./ReminderWindow";
import { pageStyles } from "./pages/pageClassNames";
import DashboardPage from "./pages/Dashboard";
import HistoryPage from "./pages/History";
import SettingsPage from "./pages/Settings";
import StatsPage from "./pages/Stats";
import { useSystemTheme } from "./useSystemTheme";

type PageKey = "dashboard" | "settings" | "history" | "stats";

type PageComponentProps = {
  isActive?: boolean;
  shouldWarmLoad?: boolean;
  onInitialLoadSettled?: () => void;
};

type PageDefinition = {
  navLabel: string;
  title: string;
  description: string;
  component: ComponentType<PageComponentProps>;
};

type AppProps = {
  windowLabel?: string;
};

const PAGE_ORDER: PageKey[] = ["dashboard", "settings", "history", "stats"];
const PAGE_WARM_LOAD_ORDER: PageKey[] = ["dashboard", "settings", "history", "stats"];

const PAGE_DEFINITIONS: Record<PageKey, PageDefinition> = {
  dashboard: {
    navLabel: "Dashboard",
    title: "Dashboard",
    description: "查看今日状态、提醒节奏与常用快捷动作。",
    component: DashboardPage,
  },
  settings: {
    navLabel: "Settings",
    title: "Settings",
    description: "配置提醒开关、间隔、静默时段与系统行为。",
    component: SettingsPage,
  },
  history: {
    navLabel: "History",
    title: "History",
    description: "回顾近期活动日志与提醒处理记录。",
    component: HistoryPage,
  },
  stats: {
    navLabel: "Stats",
    title: "Stats",
    description: "查看今日、本周与近 7 天的统计趋势。",
    component: StatsPage,
  },
};

function MainWindowApp() {
  const [activePage, setActivePage] = useState<PageKey>("dashboard");
  const [warmLoadRequested, setWarmLoadRequested] = useState<Partial<Record<PageKey, true>>>({});
  const activePageDefinition = PAGE_DEFINITIONS[activePage];
  const settledPagesRef = useRef<Set<PageKey>>(new Set());

  const handlePageInitialLoadSettled = useCallback((pageKey: PageKey) => {
    if (settledPagesRef.current.has(pageKey)) {
      return;
    }

    settledPagesRef.current.add(pageKey);

    const pageIndex = PAGE_WARM_LOAD_ORDER.indexOf(pageKey);
    const nextPage = PAGE_WARM_LOAD_ORDER[pageIndex + 1];

    if (!nextPage) {
      return;
    }

    setWarmLoadRequested((currentWarmLoadRequested) => {
      if (currentWarmLoadRequested[nextPage]) {
        return currentWarmLoadRequested;
      }

      return {
        ...currentWarmLoadRequested,
        [nextPage]: true,
      };
    });
  }, []);

  return (
    <div className="min-h-screen bg-background text-foreground">
      <div className="mx-auto flex min-h-screen w-full max-w-7xl flex-col px-4 py-6 lg:px-6 lg:py-8">
        <Card shadow="sm" className="bg-content1/95">
          <CardBody className="gap-4 p-5 lg:p-6">
            <div className="flex flex-col gap-5 xl:flex-row xl:items-start xl:justify-between">
              <div className="space-y-2">
                <p className={pageStyles.overline}>Hydration Break Reminder</p>
                <div className="space-y-1">
                  <h1 className="text-3xl font-semibold tracking-tight text-foreground lg:text-4xl">
                    {activePageDefinition.title}
                  </h1>
                  <p className={pageStyles.muted}>{activePageDefinition.description}</p>
                </div>
              </div>
            </div>

            <Tabs
              aria-label="主导航"
              color="primary"
              variant="underlined"
              destroyInactiveTabPanel={false}
              selectedKey={activePage}
              onSelectionChange={(key) => {
                setActivePage(String(key) as PageKey);
              }}
            >
              {PAGE_ORDER.map((pageKey) => {
                const page = PAGE_DEFINITIONS[pageKey];
                const PageComponent = page.component;

                return (
                  <Tab key={pageKey} title={page.navLabel}>
                    <div>
                      <PageComponent
                        isActive={activePage === pageKey}
                        shouldWarmLoad={Boolean(warmLoadRequested[pageKey])}
                        onInitialLoadSettled={() => {
                          handlePageInitialLoadSettled(pageKey);
                        }}
                      />
                    </div>
                  </Tab>
                );
              })}
            </Tabs>
          </CardBody>
        </Card>
      </div>
    </div>
  );
}

function App({ windowLabel = "main" }: AppProps) {
  useSystemTheme();

  return windowLabel === "reminder" ? <ReminderWindow /> : <MainWindowApp />;
}

export default App;

import useDarkMode, { type Theme } from "@/hooks/useDarkMode";
import InstallAppCard from "@/components/organisms/settings/InstallAppCard";
import SettingsCard from "@/components/atoms/SettingsCard/SettingsCard";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";

const THEMES: { value: Theme; label: string }[] = [
  { value: "light", label: "Hell" },
  { value: "dark", label: "Dunkel" },
  { value: "system", label: "System" },
];

function AppearanceSection() {
  const { theme, setTheme } = useDarkMode();

  return (
    <>
      <SettingsCard
        id="appearance"
        className="xl:flex-row xl:items-center xl:justify-between"
      >
        <div className="flex flex-col gap-0.5">
          <h2 className="text-base font-semibold">Erscheinungsbild</h2>
          <span className="text-[13px] text-muted-foreground">
            Farbschema der App.
          </span>
        </div>
        <Tabs value={theme} onValueChange={(v) => setTheme(v as Theme)}>
          <TabsList className="gap-1 rounded-[16px] border bg-inset p-1 group-data-horizontal/tabs:h-auto max-xl:w-full">
            {THEMES.map(({ value, label }) => (
              <TabsTrigger
                key={value}
                value={value}
                className="h-[34px] rounded-[12px] border-0 px-4 text-[13px] font-semibold text-muted-foreground data-active:bg-inset-active data-active:text-foreground dark:data-active:bg-inset-active dark:data-active:shadow-none"
              >
                {label}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      </SettingsCard>
      <InstallAppCard />
    </>
  );
}

export default AppearanceSection;

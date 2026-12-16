import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { frequencyLabels } from "@/lib/taskCategoryStyles";

export const FREQUENCY_FILTERS = [
  "ALL",
  "DAILY",
  "WEEKLY",
  "MONTHLY",
] as const;

export type FrequencyFilterValue = (typeof FREQUENCY_FILTERS)[number];

type FrequencyFilterProps = {
  value: FrequencyFilterValue;
  onChange: (value: FrequencyFilterValue) => void;
};

function FrequencyFilter({ value, onChange }: FrequencyFilterProps) {
  return (
    <Tabs
      className="max-md:w-full"
      value={value}
      onValueChange={(v) => onChange(v as FrequencyFilterValue)}
    >
      <TabsList className="gap-1 rounded-[14px] border bg-inset p-1 group-data-horizontal/tabs:h-auto max-md:w-full max-md:rounded-[16px]">
        {FREQUENCY_FILTERS.map((f) => (
          <TabsTrigger key={f} value={f} className="h-[34px] rounded-[10px] border-0 px-4 text-[13px] font-semibold text-muted-foreground data-active:bg-inset-active data-active:text-foreground dark:data-active:bg-inset-active dark:data-active:shadow-none max-md:h-8 max-md:min-w-0 max-md:rounded-[12px] max-md:px-0">
            {f === "ALL" ? "Alle" : frequencyLabels[f]}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

export default FrequencyFilter;

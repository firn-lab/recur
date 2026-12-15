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
      value={value}
      onValueChange={(v) => onChange(v as FrequencyFilterValue)}
    >
      <TabsList className="h-10 rounded-xl p-1">
        {FREQUENCY_FILTERS.map((f) => (
          <TabsTrigger key={f} value={f} className="rounded-lg px-4">
            {f === "ALL" ? "Alle" : frequencyLabels[f]}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

export default FrequencyFilter;

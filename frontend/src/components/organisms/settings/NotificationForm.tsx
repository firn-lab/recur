import type { ReactNode } from "react";
import { Switch } from "@/components/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type {
  NotificationSettings,
  ReminderLeadTime,
} from "@/types/notifications";
import { LEAD_TIME_OPTIONS } from "@/constants/taskOptions";

type NotificationFormProps = {
  values: NotificationSettings;
  disabled?: boolean;
  onFieldChange: (update: Partial<NotificationSettings>) => void;
};

function row(title: string, description: string, control: ReactNode) {
  return (
    <div className="flex items-center justify-between gap-4 py-2.5">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="text-sm font-medium">{title}</span>
        <span className="text-[13px] text-muted-foreground">{description}</span>
      </div>
      {control}
    </div>
  );
}

function NotificationForm({
  values,
  disabled,
  onFieldChange,
}: NotificationFormProps) {
  return (
    <div className="flex flex-col divide-y divide-border">
      {row(
        "Push-Benachrichtigungen",
        "Erinnerungen direkt auf dieses Gerät.",
        <Switch
          aria-label="Push-Benachrichtigungen"
          disabled={disabled}
          checked={values.pushEnabled}
          onCheckedChange={(checked) => onFieldChange({ pushEnabled: checked })}
        />,
      )}
      {row(
        "Erinnerungs-Vorlauf",
        "Standard für alle Aufgaben ohne eigene Einstellung.",
        <Select
          value={values.reminderLeadTime}
          onValueChange={(value) =>
            onFieldChange({ reminderLeadTime: value as ReminderLeadTime })
          }
        >
          <SelectTrigger
            aria-label="Erinnerungs-Vorlauf"
            disabled={disabled}
            className="w-[160px] shrink-0 rounded-[12px] border-border bg-inset px-3 text-[13px] font-medium data-[size=default]:h-[38px] dark:bg-inset"
          >
            <SelectValue>
              {(value: ReminderLeadTime) =>
                LEAD_TIME_OPTIONS.find((option) => option.value === value)
                  ?.label
              }
            </SelectValue>
          </SelectTrigger>
          <SelectContent className="w-[200px] min-w-0">
            {LEAD_TIME_OPTIONS.map((option) => (
              <SelectItem key={option.value} value={option.value}>
                {option.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>,
      )}
      <div className="opacity-55">
        {row(
          "E-Mail-Benachrichtigungen",
          "Noch nicht verfügbar.",
          <Switch
            aria-label="E-Mail-Benachrichtigungen"
            disabled
            checked={false}
          />,
        )}
      </div>
    </div>
  );
}

export default NotificationForm;

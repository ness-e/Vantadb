// shared/ui TabSet — Ark tabs: arrow-key navigation, tablist semantics.
// Controlled (value + onChange); overflow is the caller's problem (P3-6 will
// add the overflow menu when a surface needs >6 tabs).
import type { ReactNode } from "react";
import { TabContent, TabList, TabsRoot, TabTrigger } from "@ark-ui/react/tabs";

export interface TabDef {
  id: string;
  label: string;
  content: ReactNode;
}

export function TabSet({
  tabs,
  value,
  onChange,
  label,
}: {
  tabs: TabDef[];
  value: string;
  onChange: (id: string) => void;
  label: string;
}) {
  return (
    <TabsRoot
      value={value}
      onValueChange={(d) => onChange(d.value)}
      className="flex min-h-0 flex-1 flex-col"
    >
      <TabList
        aria-label={label}
        className="flex shrink-0 flex-wrap gap-1 border-b-2 border-foreground pb-2"
      >
        {tabs.map((t) => (
          <TabTrigger
            key={t.id}
            value={t.id}
            className="border-2 border-transparent px-2.5 py-1 text-xs font-semibold text-muted-foreground data-[selected]:border-foreground data-[selected]:bg-foreground data-[selected]:text-background"
          >
            {t.label}
          </TabTrigger>
        ))}
      </TabList>
      {tabs.map((t) => (
        <TabContent key={t.id} value={t.id} className="min-h-0 flex-1 overflow-auto pt-3">
          {t.content}
        </TabContent>
      ))}
    </TabsRoot>
  );
}

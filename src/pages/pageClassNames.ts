export function cx(...classNames: Array<string | false | null | undefined>) {
  return classNames.filter(Boolean).join(" ");
}

export const pageLayouts = {
  page: "flex flex-col gap-6",
  metricGrid: "grid gap-4 md:grid-cols-2 2xl:grid-cols-4",
  twoColumnGrid: "grid gap-4 2xl:grid-cols-2",
  actionGrid: "grid gap-3 sm:grid-cols-2",
  simpleList: "flex flex-col gap-3",
  metaRow: "flex flex-wrap items-center gap-2",
};

export const pageStyles = {
  overline: "text-xs font-semibold uppercase tracking-[0.18em] text-primary",
  sectionTitle: "text-lg font-semibold tracking-tight text-foreground",
  label: "text-sm font-semibold text-foreground",
  muted: "text-sm leading-6 text-default-600",
  subtle: "text-sm text-default-500",
  value: "text-3xl font-semibold tracking-tight text-foreground lg:text-4xl",
  itemSurface: "rounded-2xl border border-default-200 bg-content2/80 p-4",
  statusRow:
    "flex flex-col gap-3 rounded-2xl border border-default-200 bg-content2/80 p-4 md:flex-row md:items-start md:justify-between",
  fieldRow:
    "flex flex-col gap-4 rounded-2xl border border-default-200 bg-content2/80 p-4 lg:flex-row lg:items-start lg:justify-between",
  fieldCopy: "flex min-w-0 flex-col gap-1.5",
  fieldControl: "w-full lg:max-w-xs",
  fieldValue: "text-sm font-medium text-default-600",
};

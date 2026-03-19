import type { ReactNode } from "react";
import {
  Button,
  Card,
  CardBody,
  CardHeader,
  Chip,
  Input,
  Switch,
  type ButtonProps,
  type CardProps,
  type ChipProps,
  type InputProps,
  type SwitchProps,
} from "@heroui/react";
import { cx } from "./pageClassNames";

type PageButtonTone = "primary" | "secondary" | "ghost" | "danger" | "dangerGhost" | "headerGhost";
type PageChipTone = "default" | "primary" | "success" | "warning" | "danger";

const pageButtonProps: Record<PageButtonTone, Pick<ButtonProps, "color" | "variant">> = {
  primary: { color: "primary", variant: "solid" },
  secondary: { color: "default", variant: "flat" },
  ghost: { color: "default", variant: "light" },
  danger: { color: "danger", variant: "solid" },
  dangerGhost: { color: "danger", variant: "flat" },
  headerGhost: { color: "default", variant: "bordered" },
};

const pageButtonBaseClass = "justify-center font-semibold";
const pageButtonToneClassNames: Record<PageButtonTone, string> = {
  primary: "",
  secondary: "",
  // HeroUI light/default buttons inherit `default-foreground`, which is tuned for filled surfaces.
  // Override ghost buttons so text stays readable on transparent backgrounds without looking too bright.
  ghost: "text-foreground/80 data-[hover=true]:text-foreground",
  danger: "",
  dangerGhost: "",
  headerGhost: "",
};

const pageChipToneProps: Record<PageChipTone, Pick<ChipProps, "color" | "variant">> = {
  default: { color: "default", variant: "flat" },
  primary: { color: "primary", variant: "flat" },
  success: { color: "success", variant: "flat" },
  warning: { color: "warning", variant: "flat" },
  danger: { color: "danger", variant: "flat" },
};

type PageButtonProps = Omit<ButtonProps, "color" | "variant"> & {
  tone?: PageButtonTone;
};

export function PageButton({
  tone = "primary",
  className,
  fullWidth,
  ...props
}: PageButtonProps) {
  return (
    <Button
      {...pageButtonProps[tone]}
      {...props}
      radius="lg"
      size={tone === "headerGhost" ? "sm" : "lg"}
      spinnerPlacement="end"
      fullWidth={fullWidth ?? tone !== "headerGhost"}
      className={cx(pageButtonBaseClass, pageButtonToneClassNames[tone], className)}
    />
  );
}

type PageChipProps = Omit<ChipProps, "color" | "variant"> & {
  tone?: PageChipTone;
};

export function PageChip({
  tone = "default",
  className,
  ...props
}: PageChipProps) {
  return (
    <Chip
      {...pageChipToneProps[tone]}
      {...props}
      radius="sm"
      className={cx("font-medium", className)}
    />
  );
}

type PageInputProps = InputProps;

export function PageInput({ classNames, ...props }: PageInputProps) {
  return (
    <Input
      {...props}
      variant="bordered"
      radius="lg"
      size="lg"
      classNames={{
        inputWrapper: "shadow-none",
        ...classNames,
      }}
    />
  );
}

type PageSwitchProps = SwitchProps;

export function PageSwitch({ classNames, ...props }: PageSwitchProps) {
  const switchChildren = typeof props.children === "string" ? <span>{props.children}</span> : props.children;

  return (
    <Switch
      {...props}
      color="primary"
      classNames={{
        base: "w-full justify-end gap-3",
        label: "font-medium text-foreground",
        ...classNames,
      }}
    >
      {switchChildren}
    </Switch>
  );
}

type PageSectionProps = Omit<CardProps, "children"> & {
  title: string;
  description?: string;
  badge?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  bodyClassName?: string;
};

export function PageSection({
  title,
  description,
  badge,
  action,
  children,
  className,
  bodyClassName,
  ...props
}: PageSectionProps) {
  const hasHeader = title || description || badge || action;

  return (
    <article className="h-full">
      <Card
        {...props}
        shadow="sm"
        className={cx("h-full border border-default-200/70 bg-content1/95", className)}
      >
        {hasHeader ? (
          <CardHeader className="flex flex-col gap-4 border-b border-default-100/80 px-5 py-5 sm:flex-row sm:items-start sm:justify-between">
            <div className="space-y-1.5">
              <h3 className="text-lg font-semibold tracking-tight text-foreground">{title}</h3>
              {description ? <p className="text-sm leading-6 text-default-600">{description}</p> : null}
            </div>
            {badge || action ? (
              <div className="flex shrink-0 flex-wrap items-center gap-2">
                {badge}
                {action}
              </div>
            ) : null}
          </CardHeader>
        ) : null}
        <CardBody className={cx("gap-4 p-5", bodyClassName)}>{children}</CardBody>
      </Card>
    </article>
  );
}

type PageMetricCardProps = {
  title: string;
  value: ReactNode;
  description?: ReactNode;
  badge?: ReactNode;
  className?: string;
};

export function PageMetricCard({ title, value, description, badge, className }: PageMetricCardProps) {
  return (
    <article className="h-full">
      <Card shadow="sm" className={cx("h-full border border-default-200/70 bg-content1/95", className)}>
        <CardBody className="gap-3 p-5">
          <div className="flex items-start justify-between gap-3">
            <span className="text-sm font-semibold text-foreground">{title}</span>
            {badge}
          </div>
          <p className="text-3xl font-semibold tracking-tight text-foreground lg:text-4xl">{value}</p>
          {description ? <p className="text-sm leading-6 text-default-600">{description}</p> : null}
        </CardBody>
      </Card>
    </article>
  );
}

type PageBannerProps = {
  tone: "success" | "error";
  children: ReactNode;
};

export function PageBanner({ tone, children }: PageBannerProps) {
  const toneLabel = tone === "success" ? "成功" : "错误";
  const toneClassName =
    tone === "success"
      ? "border-success/20 bg-success/10"
      : "border-danger/20 bg-danger/10";
  const chipTone = tone === "success" ? "success" : "danger";

  return (
    <Card shadow="sm" className={cx("border", toneClassName)}>
      <CardBody className="flex flex-row items-start gap-3 p-4">
        <PageChip tone={chipTone}>{toneLabel}</PageChip>
        <p className="text-sm leading-6 text-foreground">{children}</p>
      </CardBody>
    </Card>
  );
}

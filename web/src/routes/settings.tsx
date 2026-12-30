import { createFileRoute } from "@tanstack/react-router";
import { useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ApiError } from "@/lib/api/client";
import type { ApiSettings } from "@/lib/models/settings";
import { useSettings, useUpdateSettings } from "@/lib/queries/settings";

export const Route = createFileRoute("/settings")({
  component: SettingsPage,
});

const FIELDS: { name: keyof ApiSettings; label: string; help: string }[] = [
  {
    name: "bridgeFilePath",
    label: "Bridge file",
    help: "The file the app shares with your editor and agents. It holds the card you are editing, or cards JSON waiting to be imported. Opening a card replaces its content.",
  },
  {
    name: "bulkResourcesDir",
    label: "Bulk resources folder",
    help: "Images and code files that cards reference as [[name]].",
  },
];

function errorMessage(e: Error) {
  if (!(e instanceof ApiError)) return e.message;
  try {
    return (JSON.parse(e.body) as { message?: string }).message ?? e.message;
  } catch {
    return e.message;
  }
}

function SettingsPage() {
  const { data: settings, error } = useSettings();

  return (
    <div className="max-w-2xl space-y-4 p-6">
      <h2 className="text-2xl font-semibold">Settings</h2>
      {settings ? (
        <SettingsForm key={JSON.stringify(settings)} settings={settings} />
      ) : error ? (
        <p className="text-sm text-destructive">
          Could not load settings: {errorMessage(error)}
        </p>
      ) : (
        <div className="size-6 animate-spin rounded-full border-2 border-muted border-t-foreground" />
      )}
    </div>
  );
}

function SettingsForm({ settings }: { settings: ApiSettings }) {
  const { mutate: updateSettings, isPending, error } = useUpdateSettings();
  const [draft, setDraft] = useState(settings);

  const changed = FIELDS.map((f) => f.name).filter(
    (name) => draft[name].trim() !== settings[name]
  );
  const valid = changed.every((name) => draft[name].trim() !== "");

  const submit = () => {
    if (changed.length === 0 || !valid) return;
    updateSettings(
      Object.fromEntries(changed.map((name) => [name, draft[name]])),
      { onSuccess: () => toast.success("Settings saved") }
    );
  };

  return (
    <form
      className="space-y-6"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      {FIELDS.map(({ name, label, help }) => (
        <div key={name} className="space-y-2">
          <Label htmlFor={name}>{label}</Label>
          <Input
            id={name}
            className="font-mono"
            spellCheck={false}
            aria-describedby={`${name}-help`}
            value={draft[name]}
            onChange={(e) => setDraft({ ...draft, [name]: e.target.value })}
          />
          <p id={`${name}-help`} className="text-xs text-muted-foreground">
            {help}
          </p>
        </div>
      ))}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage(error)}
        </p>
      )}
      <Button
        type="submit"
        disabled={changed.length === 0 || !valid || isPending}
      >
        Save
      </Button>
    </form>
  );
}

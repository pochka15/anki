import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { post, postForm } from "@/lib/api/client";
import { useForm } from "@tanstack/react-form";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { toast } from "sonner";

type ClipboardState =
  | { kind: "loading" }
  | { kind: "text"; text: string }
  | { kind: "image"; blob: Blob; previewUrl: string }
  | { kind: "empty" }
  | { kind: "error"; message: string };

interface PasteModalProps {
  show: boolean;
  onClose: () => void;
}

export function PasteModal({ show, onClose }: PasteModalProps) {
  const [clipboard, setClipboard] = useState<ClipboardState>({
    kind: "loading",
  });
  const previewUrlRef = useRef<string | null>(null);

  const readClipboard = useEffectEvent(async () => {
    setClipboard({ kind: "loading" });

    try {
      const items = await navigator.clipboard.read();
      for (const item of items) {
        const imageType = item.types.find((t) => t.startsWith("image/"));
        if (imageType) {
          const blob = await item.getType(imageType);
          if (previewUrlRef.current) URL.revokeObjectURL(previewUrlRef.current);
          const previewUrl = URL.createObjectURL(blob);
          previewUrlRef.current = previewUrl;
          setClipboard({ kind: "image", blob, previewUrl });
          return;
        }
        if (item.types.includes("text/plain")) {
          const blob = await item.getType("text/plain");
          const text = await blob.text();
          setClipboard({ kind: "text", text });
          return;
        }
      }
      setClipboard({ kind: "empty" });
    } catch (e) {
      setClipboard({
        kind: "error",
        message: e instanceof Error ? e.message : "Failed to read clipboard",
      });
    }
  });

  useEffect(() => {
    if (!show) return;
    queueMicrotask(() => {
      void readClipboard();
    });
  }, [show]);

  // Revoke object URL on unmount
  useEffect(() => {
    return () => {
      if (previewUrlRef.current) {
        URL.revokeObjectURL(previewUrlRef.current);
        previewUrlRef.current = null;
      }
    };
  }, []);

  return (
    <Dialog
      open={show}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Paste resource</DialogTitle>
        </DialogHeader>
        {clipboard.kind === "loading" && <p>Reading clipboard…</p>}
        {clipboard.kind === "empty" && (
          <p className="text-muted-foreground">Clipboard is empty</p>
        )}
        {clipboard.kind === "error" && (
          <p className="text-destructive">{clipboard.message}</p>
        )}
        {clipboard.kind === "text" && (
          <SnippetForm key="snippet" code={clipboard.text} onClose={onClose} />
        )}
        {clipboard.kind === "image" && (
          <ImageForm
            key="image"
            blob={clipboard.blob}
            previewUrl={clipboard.previewUrl}
            onClose={onClose}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

function SnippetForm({ code, onClose }: { code: string; onClose: () => void }) {
  const form = useForm({
    defaultValues: { title: "", language: "", description: "", code },
    onSubmit: async ({ value }) => {
      await post("/api/resources/embeds", {
        title: value.title,
        code: value.code,
        language: value.language || undefined,
        description: value.description || undefined,
      });
      toast.success("Embed added", {
        description: value.title,
      });
      onClose();
    },
  });

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        e.stopPropagation();
        void form.handleSubmit();
      }}
    >
      <div className="space-y-4">
        <form.Field
          name="title"
          validators={{
            onChange: ({ value }) =>
              !value.trim() ? "Title is required" : undefined,
          }}
        >
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="snippet-title">Title (required)</Label>
              <Input
                id="snippet-title"
                placeholder="Snippet title"
                autoFocus
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
              {field.state.meta.errors[0] && (
                <p className="text-sm text-destructive">
                  {field.state.meta.errors[0]}
                </p>
              )}
            </div>
          )}
        </form.Field>

        <form.Field name="language">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="snippet-language">Language</Label>
              <Input
                id="snippet-language"
                placeholder="e.g. typescript, python"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <form.Field name="code">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="snippet-code">Code</Label>
              <Textarea
                id="snippet-code"
                className="field-sizing-fixed h-56 font-mono text-[13px]"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <form.Field name="description">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="snippet-description">Description</Label>
              <Textarea
                id="snippet-description"
                placeholder="Optional description"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <div className="flex justify-end">
          <form.Subscribe
            selector={(state) => [state.canSubmit, state.isSubmitting] as const}
          >
            {([canSubmit, isSubmitting]) => (
              <Button type="submit" disabled={!canSubmit || isSubmitting}>
                {isSubmitting ? "Adding..." : "Add snippet"}
              </Button>
            )}
          </form.Subscribe>
        </div>
      </div>
    </form>
  );
}

function ImageForm({
  blob,
  previewUrl,
  onClose,
}: {
  blob: Blob;
  previewUrl: string;
  onClose: () => void;
}) {
  const form = useForm({
    defaultValues: { title: "", alt: "", description: "" },
    onSubmit: async ({ value }) => {
      const ext = blob.type.split("/")[1] ?? "png";
      const filename = value.title ? `${value.title}.${ext}` : `paste.${ext}`;
      const formData = new FormData();
      formData.append("file", blob, filename);
      if (value.alt) formData.append("alt", value.alt);
      if (value.description) formData.append("description", value.description);
      await postForm("/api/resources/images", formData);
      toast.success("Image added", {
        description: value.title || "image",
      });
      onClose();
    },
  });

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        e.stopPropagation();
        void form.handleSubmit();
      }}
    >
      <div className="space-y-4">
        <img
          src={previewUrl}
          alt="Clipboard preview"
          className="max-h-75 w-full rounded-md object-contain"
        />

        <form.Field
          name="title"
          validators={{
            onChange: ({ value }) =>
              !value.trim() ? "Title is required" : undefined,
          }}
        >
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="image-title">Title (required)</Label>
              <Input
                id="image-title"
                placeholder="Optional title (defaults to filename)"
                autoFocus
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <form.Field name="alt">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="image-alt">Alt text</Label>
              <Input
                id="image-alt"
                placeholder="Describe the image for accessibility"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <form.Field name="description">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="image-description">Description</Label>
              <Textarea
                id="image-description"
                placeholder="Optional description"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
            </div>
          )}
        </form.Field>

        <div className="flex justify-end">
          <form.Subscribe
            selector={(state) => [state.canSubmit, state.isSubmitting] as const}
          >
            {([canSubmit, isSubmitting]) => (
              <Button type="submit" disabled={!canSubmit || isSubmitting}>
                {isSubmitting ? "Adding..." : "Add image"}
              </Button>
            )}
          </form.Subscribe>
        </div>
      </div>
    </form>
  );
}

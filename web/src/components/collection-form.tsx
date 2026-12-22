import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useForm } from "@tanstack/react-form";
import {
  getAllCollectionNames,
  getDefaultValues,
  toCreateRequest,
  toFormValues,
  toUpdateRequest,
} from "@/lib/form-schemas/collection";
import type {
  ApiCollectionNodeResponse,
  ApiCollectionResponse,
} from "@/lib/models/collections";
import {
  useAddCollection,
  useCollectionTree,
  useUpdateCollection,
} from "@/lib/queries/collections";

interface CollectionFormProps {
  editedCollection?: ApiCollectionNodeResponse | ApiCollectionResponse | null;
  onSuccess: () => void;
}

export function CollectionForm({
  editedCollection,
  onSuccess,
}: CollectionFormProps) {
  const { data: tree = [] } = useCollectionTree();
  const { mutate: add, isPending: isAdding } = useAddCollection();
  const { mutate: update, isPending: isUpdating } = useUpdateCollection();

  const allNames = getAllCollectionNames(tree);
  const parentOptions = editedCollection
    ? allNames.filter((n) => n !== editedCollection.name)
    : allNames;

  const form = useForm({
    defaultValues: editedCollection
      ? toFormValues(editedCollection, tree)
      : getDefaultValues(),
    onSubmit: async ({ value }) => {
      if (editedCollection) {
        update(
          {
            id: editedCollection.id,
            updates: toUpdateRequest(value, editedCollection, tree),
          },
          { onSuccess }
        );
      } else {
        add(toCreateRequest(value, tree), { onSuccess });
      }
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
          name="name"
          validators={{
            onChange: ({ value }) =>
              !value.trim() ? "Name is required" : undefined,
          }}
        >
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="collection-name">Name</Label>
              <Input
                id="collection-name"
                placeholder="Collection name"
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

        <form.Field name="parentName">
          {(field) => (
            <div className="space-y-2">
              <Label htmlFor="collection-parent">Parent (optional)</Label>
              <Input
                id="collection-parent"
                list="collection-parent-options"
                placeholder="No parent (root)"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.currentTarget.value)}
                onBlur={field.handleBlur}
              />
              <datalist id="collection-parent-options">
                {parentOptions.map((option) => (
                  <option key={option} value={option} />
                ))}
              </datalist>
            </div>
          )}
        </form.Field>

        <div className="flex justify-end">
          <form.Subscribe
            selector={(state) => [state.canSubmit, state.isSubmitting] as const}
          >
            {([canSubmit, isSubmitting]) => (
              <Button
                type="submit"
                disabled={!canSubmit || isSubmitting || isAdding || isUpdating}
              >
                {isSubmitting || isAdding || isUpdating
                  ? "Saving..."
                  : editedCollection
                    ? "Save"
                    : "Add"}
              </Button>
            )}
          </form.Subscribe>
        </div>
      </div>
    </form>
  );
}

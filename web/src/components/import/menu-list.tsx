export interface MenuItem<Id extends string = string> {
  id: Id;
  label: string;
  description?: string;
}

export function MenuList<Id extends string>({
  items,
  onSelect,
}: {
  items: MenuItem<Id>[];
  onSelect: (id: Id) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          onClick={() => onSelect(item.id)}
          className="w-fit max-w-full rounded-xl border border-border bg-background px-3 py-2 text-left text-sm hover:bg-muted"
        >
          <div className="font-medium">{item.label}</div>
          {item.description && (
            <div className="text-xs text-muted-foreground">
              {item.description}
            </div>
          )}
        </button>
      ))}
    </div>
  );
}

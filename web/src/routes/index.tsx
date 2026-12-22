import { createFileRoute } from "@tanstack/react-router";

const Home = () => {
  return (
    <p className="p-6 text-sm text-muted-foreground">
      Select a collection from the sidebar.
    </p>
  );
};

export const Route = createFileRoute("/")({ component: Home });

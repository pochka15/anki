import { Link } from "@tanstack/react-router";
import { cn } from "cn";

const linkClass = cn(
  "rounded px-2 py-0.5 text-xs text-muted-foreground hover:text-foreground",
  "data-[status=active]:bg-muted data-[status=active]:text-foreground"
);

export const TopNav = () => (
  <nav className="flex h-7 shrink-0 items-center gap-1 border-b pr-3 pl-10 md:pl-3">
    <Link to="/" className={linkClass} activeOptions={{ exact: true }}>
      Collections
    </Link>
    <Link to="/repetitions" className={linkClass}>
      Repetitions
    </Link>
    <Link to="/settings" className={linkClass}>
      Settings
    </Link>
  </nav>
);

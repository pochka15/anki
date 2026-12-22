import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { type ParsedCommand, parseCommand } from "@/lib/commands";
import classes from "./CommandLine.module.css";

interface CommandLineProps {
  opened: boolean;
  onClose: () => void;
  onCommand: (command: ParsedCommand) => void;
}

export function CommandLine({ opened, onClose, onCommand }: CommandLineProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (opened) inputRef.current?.focus();
  }, [opened]);

  if (!opened) return null;

  return (
    <OpenedCommandLine
      inputRef={inputRef}
      onClose={onClose}
      onCommand={onCommand}
    />
  );
}

function OpenedCommandLine({
  inputRef,
  onClose,
  onCommand,
}: {
  inputRef: React.RefObject<HTMLInputElement | null>;
  onClose: () => void;
  onCommand: (command: ParsedCommand) => void;
}) {
  const [command, setCommand] = useState("");

  const submit = () => {
    const parsed = parseCommand(command);
    if (parsed) onCommand(parsed);
    else if (command.trim()) toast.error(`Unknown command: ${command.trim()}`);
    onClose();
  };

  return (
    <div className={classes.root}>
      <span className={classes.prompt}>:</span>
      <input
        ref={inputRef}
        className={classes.input}
        type="text"
        value={command}
        onChange={(e) => setCommand(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            submit();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          }
        }}
        autoComplete="off"
        spellCheck={false}
      />
    </div>
  );
}

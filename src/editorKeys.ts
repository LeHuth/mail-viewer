const INDENT = "  ";

/** Makes Tab indent inside a code textarea instead of moving the focus. */
export function indentOnTab(event: KeyboardEvent, update: (text: string) => void) {
  if (event.key !== "Tab" || event.shiftKey) return;
  event.preventDefault();
  const editor = event.target as HTMLTextAreaElement;
  const { selectionStart, selectionEnd, value } = editor;
  update(value.slice(0, selectionStart) + INDENT + value.slice(selectionEnd));
  requestAnimationFrame(() => editor.setSelectionRange(selectionStart + INDENT.length, selectionStart + INDENT.length));
}

/** True for Ctrl+S / Cmd+S. */
export function isSaveShortcut(event: KeyboardEvent): boolean {
  return (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s";
}

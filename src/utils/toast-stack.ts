/** The id of the element the toasts stack in. */
const STACK_ID = "toast-stack";

/**
 * Where every toast is drawn: one column at the toast spot, so two that fire together stack rather
 * than cover each other. Appended to the document, so it sits above the search modals too.
 */
export function toastStack(className: string): HTMLElement {
  const existing = document.getElementById(STACK_ID);
  if (existing !== null) return existing;
  const stack = document.createElement("div");
  stack.id = STACK_ID;
  stack.className = className;
  document.body.appendChild(stack);
  return stack;
}

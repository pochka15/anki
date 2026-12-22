// Identity tag so Prettier/ESLint can find and sort Tailwind classes in
// extracted style strings, e.g. `const cardStyles = tw`flex gap-2``.
export function tw(strings: TemplateStringsArray, ...values: unknown[]) {
  return String.raw({ raw: strings }, ...values);
}

/**
 * Compact sticky section jump bar for narrow layouts (P5-02).
 *
 * Rendered on Presets/Diagnostics/Analysis; CSS reveals it only at
 * ≤560px so desktop keeps the existing full listing. Links jump to the
 * existing in-page anchors (which carry `scroll-margin-top`).
 */
export function SectionJump({
  links,
  label = "Jump to section",
}: {
  links: readonly { href: string; label: string }[];
  label?: string;
}) {
  return (
    <nav className="section-jump" aria-label={label}>
      {links.map((link) => (
        <a key={link.href} className="section-jump-link" href={link.href}>
          {link.label}
        </a>
      ))}
    </nav>
  );
}

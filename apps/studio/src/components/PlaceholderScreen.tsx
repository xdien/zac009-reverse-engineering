import type { NavItem, PlaceholderCopy } from "../navigation";

interface PlaceholderScreenProps {
  item: NavItem;
  copy: PlaceholderCopy;
  onBack: () => void;
}

export function PlaceholderScreen({
  item,
  copy,
  onBack,
}: PlaceholderScreenProps) {
  return (
    <section className="page" aria-labelledby="placeholder-heading">
      <div className="page-header">
        <p className="eyebrow">
          Navigation placeholder · planned · {item.label}
        </p>
        <h1 id="placeholder-heading">{copy.title}</h1>
        <p className="lede">{copy.description}</p>
      </div>

      <div className="card placeholder-card">
        <div className="card-header">
          <div>
            <p className="card-kicker">{item.code} · not implemented in this scaffold</p>
            <h2>Planned screen</h2>
          </div>
          <span className="badge badge-neutral">No fake data</span>
        </div>
        <p>
          This route exists only to establish navigation for later Phase 3 slices. No
          controls, values, curves or presets are simulated here, and no backend
          command is wired to it yet.
        </p>
        <h3>Intended scope (later slice)</h3>
        <ul className="bullet-list">
          {copy.bullets.map((bullet) => (
            <li key={bullet}>{bullet}</li>
          ))}
        </ul>
        <p className="muted">{copy.phase}</p>
        <div className="actions">
          <button type="button" className="button button--primary" onClick={onBack}>
            Return to Connection
          </button>
        </div>
      </div>
    </section>
  );
}

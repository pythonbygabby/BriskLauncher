/**
 * Mod Browser — Phase 5 target state. Modrinth catalog with cross-play
 * compatibility checks built in. No placeholder listings.
 */
export function ModBrowserView() {
  return (
    <section className="view active" data-view-panel="mods">
      <div className="page-head">
        <h2 className="page-title">Mod Browser</h2>
        <span className="page-sub">
          Find Fabric mods for your world and install them without touching
          folders.
        </span>
        <div className="page-actions">
          <span className="phase-tag">Phase 5</span>
        </div>
      </div>

      <div className="panel">
        <div className="mods-grid">
          <div className="mods-intro">
            <span className="mods-icon">
              <svg aria-hidden="true"><use href="#i-mods" /></svg>
            </span>
            <h3 className="mods-title">Mod browsing arrives in Phase 5.</h3>
            <p className="mods-copy">
              Brisk won&rsquo;t fill this space with placeholder listings. This
              tab connects to Modrinth once the mod manager is built, and checks
              compatibility before anything touches a world.
            </p>
            <div className="mods-meta">
              <span>Modrinth API</span>
              <i />
              <span>Per-world mod folders</span>
              <i />
              <span>No fake catalog</span>
            </div>
          </div>
          <div className="mods-scope">
            <div className="scope-eyebrow">Planned surfaces</div>
            <div className="scope-item">
              <span className="scope-idx">01</span>
              <div>
                <div className="scope-title">Search &amp; versions</div>
                <div className="scope-copy">
                  Find Fabric mods on Modrinth and match them to the world&rsquo;s
                  Minecraft version.
                </div>
              </div>
            </div>
            <div className="scope-item">
              <span className="scope-idx">02</span>
              <div>
                <div className="scope-title">Cross-play checks</div>
                <div className="scope-copy">
                  Flag mods that break Bedrock players before a friend gets
                  kicked on join.
                </div>
              </div>
            </div>
            <div className="scope-item">
              <span className="scope-idx">03</span>
              <div>
                <div className="scope-title">One-click install</div>
                <div className="scope-copy">
                  Install into the selected world&rsquo;s own mod folder, never a
                  shared pile.
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

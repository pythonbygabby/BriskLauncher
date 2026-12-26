export function ModBrowserView() {
  return (
    <section className="view">
      <header className="view-header">
        <div>
          <h1>Mod Browser</h1>
          <p className="view-subtitle">Find Fabric mods for your world and install them without touching folders.</p>
        </div>
      </header>

      <div className="placeholder-card">
        <div className="placeholder-art" aria-hidden="true">
          <svg viewBox="0 0 64 64">
            <path d="M32 8 12 20v24l20 12 20-12V20L32 8Z" />
            <path d="M12 20l20 12 20-12M32 32v24" />
          </svg>
        </div>
        <div>
          <span className="pill pill-muted">Phase 5</span>
          <h2>Modrinth, built in</h2>
          <p>
            Search by your profile&rsquo;s Minecraft version, preview metadata, and one-click install. Mods are routed
            to <code>server/mods/</code> or <code>client_mods/</code> automatically.
          </p>
          <p>
            <strong>Cross-Play Safe Mode</strong> (on by default) hides mods that would stop Bedrock, mobile, or
            console friends from joining.
          </p>
        </div>
      </div>
    </section>
  );
}

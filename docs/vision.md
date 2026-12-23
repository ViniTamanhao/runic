# Vision

Runic.md aims to be an open-source editor for people who want to keep their writing in ordinary Markdown files. Opening a document in another editor should always be possible. A network account, private database or synchronization service must never be a prerequisite for writing.

Prioritize legibility, predictable selection and low input latency. Use type hierarchy, spacing and contrast first. Add motion only when it helps someone follow a change, and respect reduced motion. Keep syntax recoverable while styling it. Editing behavior should remain useful to another Rust application without adopting Runic's window or navigation.

Keep rendering native through Rune. Use its text shaping, layout, accessibility and window services. Future transparency and subtle blur should clarify depth only where the platform supports it and retain an opaque, high-contrast fallback. Spring-based transitions should respond immediately to interrupted gestures, settle promptly and yield to reduced motion. Preserve the insertion point and selection throughout. Measure keystroke latency, first layout, idle CPU and memory on real desktops. Avoid continuous redraws at rest. The [roadmap](roadmap.md) separates this direction from the opaque 0.3.0 surfaces.

Start on Linux. Learn from real editing sessions before adding configuration. A vault, graph, plugin ecosystem, AI tools and mobile clients are outside the initial editor. Future synchronization providers should work with user-controlled files and remain optional. Runic uses the MIT license.

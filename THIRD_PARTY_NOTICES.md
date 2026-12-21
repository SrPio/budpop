# Third party notices

BudPop is built on the following open source projects. Their full license texts ship with each package (`~/.cargo/registry` for Rust crates, `node_modules` for npm packages).

| Component | Use | License |
|---|---|---|
| [Tauri](https://tauri.app) and plugins `single-instance`, `autostart` | Desktop shell, tray, windows | MIT or Apache-2.0 |
| [windows-rs](https://github.com/microsoft/windows-rs) | Windows Runtime and Win32 bindings | MIT or Apache-2.0 |
| [serde](https://serde.rs), serde_json | Serialization | MIT or Apache-2.0 |
| [log](https://github.com/rust-lang/log) | Logging facade | MIT or Apache-2.0 |
| [Vue](https://vuejs.org) | User interface | MIT |
| [three.js](https://threejs.org) (including `RoundedBoxGeometry`, `RoomEnvironment`, `GLTFLoader` and the meshopt decoder from its examples) | 3D rendering, GLB loading | MIT |
| [Vite](https://vite.dev), @vitejs/plugin-vue, TypeScript, vue-tsc | Build tooling (not shipped) | MIT / Apache-2.0 |

No third party images or fonts are bundled; the UI uses the fonts installed with Windows. The default 3D models are generated in code.

## 3D models

Models added to `crates/budpop/public/models/` are listed here with their author, source and license (see `docs/3d-models.md`).

| File | Model | Author | Source | License |
|---|---|---|---|---|
| none yet | | | | |

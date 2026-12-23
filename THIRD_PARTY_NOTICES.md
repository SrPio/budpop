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

No third party images or fonts are bundled; the UI uses the fonts installed with Windows.

## 3D models

Models in `crates/budpop/public/models/` are listed here with their author, source and license (see `docs/3d-models.md`). The headset models were modified for BudPop: split into case, lid and buds, posed closed for the opening animation, reduced in polygons, and compressed (meshopt geometry, WebP textures). The Xbox style controller was modified too: logos and word mark removed, light tintable body, turned to face the front, reduced in polygons and compressed the same way. In the DualSense the word mark was removed, the logo shaped home button replaced with a plain round one, and the light parts split off so they can be tinted; it was also turned to face the front, reduced in polygons and compressed the same way.

| File | Model | Author | Source | License |
|---|---|---|---|---|
| `airpods-pro.glb` | "Airpods Pro With Magsafe Charging Case Ios15" | [polyman Studio](https://sketchfab.com/Polyman_3D) | [Sketchfab](https://sketchfab.com/3d-models/airpods-pro-with-magsafe-charging-case-ios15-52e5f28b37f94f05b6c0768773137689) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `airpods-4.glb` | "AirPods 4" | [Falah3D](https://sketchfab.com/3dFalah) | [Sketchfab](https://sketchfab.com/3d-models/airpods-4-e44730974131402eb496352cab19c82e) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `stem.glb` | "AirPods (3ᵉ génération)" | [polyman Studio](https://sketchfab.com/Polyman_3D) | [Sketchfab](https://sketchfab.com/3d-models/airpods-3e-generation-ed331e742ab944e683dcddd59ab0713e) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `bean.glb` | "TWS buds \| Low poly \| Sci-fi \| Blender" | [Himesh Singh](https://sketchfab.com/Himesh_Singh) | [Sketchfab](https://sketchfab.com/3d-models/tws-buds-low-poly-sci-fi-blender-d05c7996482f451ab405f9323e22eece) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `headphones.glb` | "Airpods max sky blue" | [polyman Studio](https://sketchfab.com/Polyman_3D) | [Sketchfab](https://sketchfab.com/3d-models/airpods-max-sky-blue-3d0643db08fc4ef89bda55a74077ece4) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `gamepad.glb` | "Xbox Elite Controller" | [Rusfort](https://sketchfab.com/Rusfort) | [Sketchfab](https://sketchfab.com/3d-models/xbox-elite-controller-32aad0ff25f7446b8afe649ea3cc9e43) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `dualsense.glb` | "Playstation 5 Dualsense" | [AHarmlessPotato](https://sketchfab.com/AHarmlessPotato) | [Sketchfab](https://sketchfab.com/3d-models/playstation-5-dualsense-878c1f882808477ab81c2fe86d5a3936) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |

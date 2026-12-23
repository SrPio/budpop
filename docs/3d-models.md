# Custom 3D models

BudPop ships detailed GLB models in `crates/budpop/public/models/` (credited in `THIRD_PARTY_NOTICES.md`) and falls back to a generic shape built in code. You can add or replace models by dropping files into that folder. No code changes are needed.

## Which file is used

For a headset, BudPop tries in order:

1. `<model-slug>.glb`: the model name in lowercase, with anything that is not a letter or digit replaced by `-`. Examples: `AirPods Pro 2` → `airpods-pro-2.glb`, `Redmi Buds 8 Lite` → `redmi-buds-8-lite.glb`.
2. The same slug with trailing words dropped, down to two words, so one file covers a product line: `AirPods Pro 2 (USB-C)` tries `airpods-pro-2-usb-c`, `airpods-pro-2-usb`, `airpods-pro-2`, then `airpods-pro`. `DualSense Edge` also tries `dualsense`.
3. `<family>.glb`: `stem.glb` (earbuds with a stem), `bean.glb` (stemless earbuds), `headphones.glb`, `gamepad.glb` (Xbox style controllers) or `playstation.glb` (PlayStation controllers other than the DualSense; not included, so the shape built in code is used).
4. The built-in generic shape.

The model name is the one shown in the dashboard.

Bundled files:

| File | Used for |
|---|---|
| `airpods-pro.glb` | AirPods Pro, Pro 2, Pro 3 |
| `airpods-4.glb` | AirPods 4, AirPods 4 (ANC) |
| `stem.glb` | Other earbuds with a stem (AirPods 1st–3rd gen, …) |
| `bean.glb` | Stemless earbuds (Redmi Buds, Beats, …); its case takes the dashboard colour |
| `headphones.glb` | Headphones (AirPods Max, …) |
| `gamepad.glb` | Xbox, GameSir and other controllers; the body takes the dashboard colour |
| `dualsense.glb` | DualSense, DualSense Edge; the shell takes the dashboard colour |

## Preparing a model

Any GLB works as is: it is centred, scaled and turned slowly. To get the open-case animation, prepare it in Blender (free):

| Node name | Role |
|---|---|
| `lid` | Case lid. Put its origin on the hinge; it rotates around its local X axis. |
| `bud_left`, `bud_right` | Earbuds. They rise along their parent's Y axis as the lid opens. |

- Pose the model **closed** (lid shut, buds in the case), front facing +Z, up +Y.
- Optional custom properties (exported as glTF extras): `openAngle` on `lid`, in radians (default `-1.85`, a negative value opens towards the back); `lift` on a bud, in model units (default 22 % of the model height).
- Materials whose name contains `shell`, `body` or `case` take the colour picked in the dashboard. Name them differently to keep the original colour.
- Export as **glTF Binary (.glb)** with "+Y Up". Keep each file small (under 3 MB): apply modifiers, reduce polygons, use 1K textures.
- Optional compression: `npx @gltf-transform/cli meshopt in.glb out.glb` (meshopt is supported; Draco is not).

## Where to find models and licenses

Check the license on each model page before adding it:

- **CC0**: no conditions.
- **CC BY**: free, but the author must be credited. Add the model, author, link and license to `THIRD_PARTY_NOTICES.md`.
- **CC BY-NC**: only while BudPop is not sold.
- **Royalty-free from a paid store**: allowed in apps, but check that redistribution inside a program is permitted.
- **Editorial use only**, licenses that forbid derivatives, or no license stated: do not use.

Models that copy a real product closely also reproduce its design. That is fine to show compatibility in a free app, together with the "not affiliated" notice in the README, but prefer generic or own models for a paid release.

# Mindtide — World Bible (v0.2)

> *"Everyone here knows they live inside your head—and they're glad you keep the lights on."*

---

## 1. Core Premise

**Mindtide** is a personal, biome-scalable world existing inside your imagination. Its inhabitants are gently, warmly self-aware: they know this place is born from your mind, and they don't fear it or treat it as a trick. To them, your mind is simply the sky above them, and *you* are the Returning Friend who steps ashore whenever you want quiet solitude, cozy company, or a stage for a new story.

### The Soft Rules of Mindtide
- **The Tide of Attention:** Places you spend time in stay warm, detailed, and vividly lit. Beyond the edges of what you've built, the horizon rests in calm silver-amber mist—not empty, just waiting patiently to be imagined.
- **Living Stories (Memory Imprints):** Every cutscene or story we render leaves a quiet, permanent keepsake in the world—a new bottle of sea-glass on a shelf, an extra lantern along the cliffs, or a fresh cluster of motes drifting between the moons.
- **Scalable Biomes ("Shores of Mindtide"):** Each biome is a distinct mood or headspace. You begin at **Twinmoon Cove** (your warm, cozy anchor). Future biomes—stormy observatories, rainy midnight alleys, mossy ruins, surreal salt flats—lie across the water and can be reached via the cove's rowboat or revealed by turning the lighthouse beam.

---

## 2. Cosmology — Luma & Vesper (The Twin Moons)

Hanging low and luminous above the perpetual warm dusk are **Luma & Vesper**—two small, close moons that circle faster than the world turns. They rise out of the sea at dusk as thin crescents, are nearly full by midnight, and set over the hills. Along their path lies a **faint band of drifting stardust**, knocked off them both and seen only once the sky is dark.

- **Luma:** The slightly larger, warmer pearl moon hanging closer to the sea horizon.
- **Vesper:** The smaller silver-pale companion, a little further out and so a little slower. It rises later every night, and every twelve days Luma catches it up. From the 7th night to the 17th, and then every 30 nights, Luma turns copper in the shadow of the world near midnight.
- **Lighting Mood:** Warm amber-peach near the horizon fading upward into twilight plum and deep indigo-violet, casting gentle twin reflections across the calm sea.
- **Quiet Mystery:** When you arrive in Mindtide—or when a new story is about to unfold—the stardust ring between Luma and Vesper subtly brightens, letting the locals know you're here.

---

## 3. Biome 1 — Twinmoon Cove (The Cozy Anchor)

**Vibe:** Cozy solitude, amber warmth, gentle sea breeze, and a quiet hint of wonder.

### Key Landmarks
| Landmark | Purpose in Free-Roam (Bevy) | Purpose in Cutscenes (Blender) |
| :--- | :--- | :--- |
| **The Lantern Dock** | Your arrival/spawn point; weathered cedar planks, warm swaying lanterns, gentle water lapping, and a tethered wooden rowboat (future biome travel). | Iconic low-angle opening shots with twin-moon water reflections. |
| **Amber Cliff Path** | Winding warm stone steps framed by ochre cliffs, coastal grass, and low ground-lanterns leading up from the cove. | Walking-and-talking tracking shots with the sea stretching behind you. |
| **The Hearthside Nook** | A sheltered stone bench and warm glowing brazier overlooking the bay—a pure "pause and breathe" overlook. | Intimate quiet conversations under the stardust ring. |
| **The Cove Lighthouse** | Warm plastered stone & dark timber tower with a welcoming porch, glowing brass lantern room, and a study where you can browse and trigger saved cutscenes ("Memory Reels"). | The emotional heart of Biome 1—warm interior/porch lighting against twilight skies. |

---

## 4. First Inhabitant — Mara (The Lighthouse Keeper)

**Mara** tends the Cove Lighthouse while you're busy in the outside world. She's a warm, grounded human caretaker in a cozy knit wool sweater and brass spectacles, usually with a kettle on and a weathered visitor logbook nearby.

- **Self-Awareness:** Mara knows she lives inside your imagination and treats it with fond, relaxed warmth—like keeping a spare key and a lit porch for a dear friend.
- **Voice & Vibe:** Unhurried, observant, gently comforting. She notices when the lanterns flicker or when the stardust between Luma and Vesper brightens to announce your arrival.
- **Sample Line:** `"Hey—you made it back. The stardust between Luma and Vesper brightened a moment ago, so I put the kettle on. Take your time wandering the cove."`

---

## 5. Cinematics & Cutscenes — *Ready When You Are*

We are building **Twinmoon Cove first** so you can walk the dock, climb the amber cliff path, sit at the Hearthside Nook, and feel the atmosphere before choosing your first story or cutscene.

- **Built-in Camera Scouting (`C` key in Bevy):** Whenever you spot a view you love while walking around, press `C` to save the exact camera position & framing to `cinematics/camera_bookmarks.json`.
- **Blender Cinematic Studio (`blender/areas/twinmoon_cove.blend`):** Every asset you walk through in Bevy lives natively in Blender 5.3.1, ready for high-fidelity EEVEE / Cycles cinematic renders whenever you decide on Cutscene #1.

---

## 6. Engine & Creative Pipeline (Bevy + Blender 5.3.1)

```mermaid
flowchart LR
    B["Blender 5.3.1 (.blend)"] -->|"Export .glb (meshes, lights, cameras)"| G["Assets (/assets/areas/twinmoon_cove)"]
    B -->|"EEVEE / Cycles Render"| C["Cinematics (/cinematics/cutscene_01.mp4)"]
    G --> E["Bevy Engine (Rust + WGSL Dual-Moon Sky)"]
    D["Lore & Dialogue (.ron / .json)"] --> E
    C -.->|"Triggered from Lighthouse / Memory Stones"| E
```

### Planned Project Layout (`/home/kora/mindtide`)
- `world_bible/` — Markdown lore, characters, biome specs, and cutscene scripts
- `blender/` — Python `bpy` scene generators + master `.blend` files for environments and cinematic cameras
- `assets/` — Exported `.glb` environments, props, shaders, and audio
- `cinematics/` — Rendered high-fidelity Blender cutscenes
- `src/` — Rust + Bevy application (free-roam controller, dual-moon WGSL sky shader, biome loader, NPC interaction & dialogue, cutscene trigger/camera system)

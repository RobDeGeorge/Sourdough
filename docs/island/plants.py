"""One page on what else could grow here: docs/island/plants.html, from the photographs in reference/.

    python3 docs/island/plants.py
"""
import html
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CREDIT = {m[1]: (m[2], m[3], m[4]) for m in re.finditer(r"^\| `([^`]+)` \| \[.*?\]\((\S+)\) \| (.*?) \| (.*?) \|$", (ROOT / "reference/SOURCES.md").read_text(), re.M)}

# name, latin, height, where in the cove, where on the island, why here, how it would be made, cost, photographs with what they show
PLANTS = [
    ("Bracken", "Pteridium aquilinum", "0.6 to 1.5 m", "Under the pines behind the house and up the slope", "Pine wood, waterfall and stream",
     "The fern of pine woods and heaths. It fills the bare floor between the trunks, which is what makes our wood look empty now.",
     "Flat fronds, five to nine to a plant; in brown as well as green", "Low", [("bracken/01.jpg", "a whole wood of it"), ("bracken/02.jpg", "one plant"), ("bracken/03.jpg", "fronds")]),
    ("Thrift", "Armeria maritima", "5 to 25 cm", "Ledges and edge of the bluff, cracks in the rock", "Rocky cape",
     "The pink cushion of sea cliffs. It lives in salt spray where little else does, and softens the line between rock and turf.",
     "Our grass tussock made short and round, with flower heads on stalks", "Very low", [("thrift/01.jpg", "in flower"), ("thrift/02.jpg", "going over"), ("thrift/03.jpg", "flower")]),
    ("Oxeye daisy", "Leucanthemum vulgare", "30 to 70 cm", "Patches in the meadow, along the path", "Meadow",
     "White flowers in the grass can be seen from far, and give an even green meadow some light and depth.",
     "Grown like our grass; a flower is a few triangles, and far off one dot", "Very low", [("daisy/01.jpg", "in the meadow"), ("daisy/02.jpg", "stalks and leaves"), ("daisy/03.jpg", "flower")]),
    ("Heather", "Calluna vulgaris, with bell heather", "20 to 60 cm", "A few cushions on top of the bluff", "The hill and heath: most of what grows there",
     "It turns a whole hill purple. No other plant changes the island as much, seen from the ship too.",
     "Low round bushes near by; far off the colour of the ground does the work", "Middling, because there are so many", [("heather/01.jpg", "on the heath"), ("heather/02.jpg", "one bush"), ("heather/03.jpg", "flowers"), ("heather/04.jpg", "bell heather")]),
    ("Gorse", "Ulex europaeus", "1 to 2.5 m", "Slope beside the path, edge of the wood", "Heath, cape, above the sheltered bay",
     "Dark, spiny and yellow, on windy coasts right to the cliff's edge. It stands between low grass and tall trees, where we have next to nothing.",
     "A bush like our lantana, with spines for leaves", "Middling", [("gorse/01.jpg", "above the sea"), ("gorse/02.jpg", "one bush"), ("gorse/03.jpg", "spines and buds")]),
    ("Hawthorn bent by the wind", "Crataegus monogyna", "2 to 4 m", "One, alone, on the bluff", "Two or three on the hill and the cape",
     "It shows the wind on a still day. One tree people remember and find their way by.",
     "Each one made singly, the way the pines are", "Low: only a few stand", [("hawthorn/01.jpg", "above the sea"), ("hawthorn/02.jpg", "in leaf, among heather"), ("hawthorn/03.jpg", "bark, of a close relative")]),
    ("Sea holly", "Eryngium maritimum", "30 to 60 cm", "Top of the beach, where the sand meets the grass", "Dunes",
     "Blue-grey and prickly, straight out of bare sand. A colour we do not have.",
     "Stiff, folded leaves; a dozen plants are enough", "Low", [("sea-holly/01.jpg", "on the dune"), ("sea-holly/02.jpg", "one plant"), ("sea-holly/03.jpg", "leaves")]),
    ("Foxglove", "Digitalis purpurea", "1 to 1.8 m", "Edge of the wood, beside the house", "Clearings, by the waterfall",
     "Tall purple spires among the ferns, where light falls into the wood.",
     "Our mullein with other flowers and leaves", "Low", [("foxglove/01.jpg", "among bracken"), ("foxglove/02.jpg", "whole plant"), ("foxglove/03.jpg", "leaves, first year")]),
    ("Common reed", "Phragmites australis", "2 to 3 m", "Nowhere: it needs still water", "All round the lagoon",
     "It makes the lagoon a lagoon. It sways and closes the view, so that one finds the water suddenly.",
     "Stems like tall grass with a plume; thick stands are what costs", "High, if they are dense", [("reed/01.jpg", "a stand"), ("reed/02.jpg", "at the water"), ("reed/03.jpg", "plumes")]),
    ("Grey willow", "Salix cinerea", "3 to 6 m", "Nowhere", "Lagoon and lower stream",
     "The round, grey-green bush of wet ground, between reeds and wood.",
     "Many thin stems from one foot; the way the birch is grown should serve", "Middling", [("willow/01.jpg", "whole bush"), ("willow/02.jpg", "stems"), ("willow/03.jpg", "catkins")]),
]

e = html.escape
rows, used = [], []
for n, (name, latin, high, cove, island, why, how, cost, shots) in enumerate(PLANTS, 1):
    pics = "".join(f'<figure><img src="../../reference/{f}" alt="{e(name)}, {e(what)}"><figcaption>{e(what)}</figcaption></figure>' for f, what in shots)
    used += [(f, name) for f, _ in shots]
    rows.append(f'''<section><div class="words"><h2>{n}. {e(name)} <i>{e(latin)}</i></h2><p>{e(why)}</p>
<dl><dt>In the cove</dt><dd>{e(cove)}</dd><dt>On the island</dt><dd>{e(island)}</dd><dt>Height</dt><dd>{e(high)}</dd><dt>How</dt><dd>{e(how)}</dd><dt>Cost</dt><dd>{e(cost)}</dd></dl></div><div class="pics">{pics}</div></section>''')
credits = "; ".join(f'<a href="{e(CREDIT[f][0])}">{e(name)} {f[-6:-4]}</a> {e(html.unescape(CREDIT[f][1]))} ({e(CREDIT[f][2])})' for f, name in used)

(Path(__file__).parent / "plants.html").write_text(f'''<!doctype html><html lang="en"><meta charset="utf-8"><title>What else could grow here</title><style>
body {{ margin: 0; background: #f6f2ea; color: #20201d; font: 17px/1.45 "Liberation Sans", Arial, sans-serif; }}
main {{ width: 1096px; margin: 0 auto; padding: 42px 52px; }}
h1 {{ font-size: 38px; margin: 0 0 8px; }} h2 {{ font-size: 21px; margin: 0 0 4px; }} h2 i {{ font-weight: 400; font-size: 15px; color: #6b675d; }}
p {{ margin: 0 0 8px; }} .lead {{ max-width: 900px; }}
section {{ display: grid; grid-template-columns: 470px 1fr; gap: 22px; padding: 16px 0; border-top: 1px solid #d9d2c3; }}
dl {{ display: grid; grid-template-columns: 105px 1fr; gap: 1px 10px; margin: 0; font-size: 15px; }} dt {{ color: #6b675d; }} dd {{ margin: 0; }}
.pics {{ display: flex; gap: 8px; }} figure {{ margin: 0; flex: 1; min-width: 0; }} img {{ width: 100%; height: 190px; object-fit: cover; border-radius: 3px; display: block; }}
figcaption, .credit {{ font-size: 13px; color: #6b675d; }} .credit {{ line-height: 1.5; border-top: 1px solid #d9d2c3; padding-top: 12px; }} .credit a {{ color: inherit; }}
.first {{ background: #e9e1cf; padding: 12px 16px; margin: 16px 0 20px; border-radius: 3px; }}
</style><main><h1>What else could grow here</h1>
<p class="lead">Ten plants for the cove and the small island. We have pines, lantana, beach grass, mallow and chickweed; mullein is made but not live, and birch is begun. All ten below grow wild on the Atlantic coasts of Britain and Ireland, where the island plan takes its model from.</p>
<p class="lead">First comes what changes the place most for the least work and the least drawing. The costs are my estimates; nothing is built or measured.</p>
<p class="first"><b>To begin with, in the cove as it is:</b> bracken under the pines, thrift on the rocks, daisies in the meadow. <b>For the island:</b> heather first, then reeds when there is a lagoon.</p>
{"".join(rows)}
<p class="credit"><b>In real life they do not all flower together:</b> thrift and daisies from spring into summer, foxglove in early summer, heather in late summer, gorse mostly in spring. The world has no seasons yet, so somebody has to choose: one time of year, or all at once.</p>
<p class="credit">Photographs from Wikimedia Commons, for reference only; none goes into the game. {credits}.</p></main></html>''')
print(len(PLANTS), "plants,", len(used), "photographs")

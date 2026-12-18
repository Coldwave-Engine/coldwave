-- The pieces cut into chunks by tools/fracture.py: each chunk a body of its own, laid where its
-- part of the piece was. Per chunk: its file, its middle in the piece (x, y, z in the kit's units,
-- y up) and its box (w, h, d). Written by tools/chunklist.py.
return {
    ["tower-base"] = {
        { "art/castle/tower-base.0.glb", -0.2500, 0.3300, -0.2500, 0.5000, 0.6600, 0.5000 },
        { "art/castle/tower-base.1.glb", -0.2500, 0.3300, 0.2500, 0.5000, 0.6600, 0.5000 },
        { "art/castle/tower-base.2.glb", -0.2500, 0.9850, -0.2500, 0.5000, 0.6500, 0.5000 },
        { "art/castle/tower-base.3.glb", -0.2500, 0.9850, 0.2500, 0.5000, 0.6500, 0.5000 },
        { "art/castle/tower-base.4.glb", 0.2500, 0.3300, -0.2500, 0.5000, 0.6600, 0.5000 },
        { "art/castle/tower-base.5.glb", 0.2500, 0.3300, 0.2500, 0.5000, 0.6600, 0.5000 },
        { "art/castle/tower-base.6.glb", 0.2500, 0.9850, -0.2500, 0.5000, 0.6500, 0.5000 },
        { "art/castle/tower-base.7.glb", 0.2500, 0.9850, 0.2500, 0.5000, 0.6500, 0.5000 },
    },
    ["tower-square-base"] = {
        { "art/castle/tower-square-base.0.glb", -0.2500, 0.5050, -0.2500, 0.5000, 1.0100, 0.5000 },
        { "art/castle/tower-square-base.1.glb", -0.2500, 0.5050, 0.2500, 0.5000, 1.0100, 0.5000 },
        { "art/castle/tower-square-base.2.glb", 0.2500, 0.5050, -0.2500, 0.5000, 1.0100, 0.5000 },
        { "art/castle/tower-square-base.3.glb", 0.2500, 0.5050, 0.2500, 0.5000, 1.0100, 0.5000 },
    },
    ["tower-square-mid"] = {
        { "art/castle/tower-square-mid.0.glb", -0.2325, 0.2500, -0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid.1.glb", -0.2325, 0.2500, 0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid.2.glb", -0.2325, 0.7550, -0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid.3.glb", -0.2325, 0.7550, 0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid.4.glb", 0.2325, 0.2500, -0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid.5.glb", 0.2325, 0.2500, 0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid.6.glb", 0.2325, 0.7550, -0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid.7.glb", 0.2325, 0.7550, 0.2325, 0.4650, 0.5100, 0.4650 },
    },
    ["tower-square-mid-windows"] = {
        { "art/castle/tower-square-mid-windows.0.glb", -0.2325, 0.2500, -0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid-windows.1.glb", -0.2325, 0.2500, 0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid-windows.2.glb", -0.2325, 0.7550, -0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid-windows.3.glb", -0.2325, 0.7550, 0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid-windows.4.glb", 0.2325, 0.2500, -0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid-windows.5.glb", 0.2325, 0.2500, 0.2325, 0.4650, 0.5000, 0.4650 },
        { "art/castle/tower-square-mid-windows.6.glb", 0.2325, 0.7550, -0.2325, 0.4650, 0.5100, 0.4650 },
        { "art/castle/tower-square-mid-windows.7.glb", 0.2325, 0.7550, 0.2325, 0.4650, 0.5100, 0.4650 },
    },
    ["wall"] = {
        { "art/castle/wall.0.glb", -0.2500, 0.2100, -0.0000, 0.5000, 0.4200, 1.0000 },
        { "art/castle/wall.1.glb", -0.2356, 0.6400, -0.0000, 0.4712, 0.4400, 1.0000 },
        { "art/castle/wall.2.glb", -0.2500, 1.0850, -0.0000, 0.5000, 0.4500, 1.0000 },
        { "art/castle/wall.3.glb", 0.2500, 0.2100, -0.0000, 0.5000, 0.4200, 1.0000 },
        { "art/castle/wall.4.glb", 0.2450, 0.6400, -0.0000, 0.4900, 0.4400, 1.0000 },
        { "art/castle/wall.5.glb", 0.2500, 1.0850, -0.0000, 0.5000, 0.4500, 1.0000 },
    },
    ["wall-doorway"] = {
        { "art/castle/wall-doorway.0.glb", -0.2500, 0.2750, -0.0000, 0.5000, 0.5500, 1.0000 },
        { "art/castle/wall-doorway.1.glb", -0.2500, 0.7650, -0.0000, 0.5000, 0.4300, 1.0000 },
        { "art/castle/wall-doorway.2.glb", -0.2500, 1.1450, -0.0000, 0.5000, 0.3300, 1.0000 },
    },
}

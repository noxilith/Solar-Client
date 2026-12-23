package gg.stier.solarclient.client;

import com.mojang.blaze3d.platform.NativeImage;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;
import org.lwjgl.stb.STBTTFontinfo;
import org.lwjgl.stb.STBTruetype;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;

/**
 * Crisp UI text, done the way Torii does it: Inter is rasterised with stb_truetype at the size it is drawn
 * at in real screen pixels (not scaled-up GUI units), a quarter pixel apart horizontally, and cached in one
 * coverage atlas. Layout is the sum of the glyphs' advances. Text is drawn pixel-for-pixel.
 */
public final class SolarFont {
	private static final int ATLAS = 1024;
	private static final Identifier ATLAS_ID = Identifier.fromNamespaceAndPath("solarclient", "font_atlas");

	private record Key(int face, int glyph, int size100, int sub) {}

	private record Entry(int u, int v, int w, int h, int xoff, int yoff) {}

	private static final Entry EMPTY = new Entry(0, 0, 0, 0, 0, 0);

	/** One font file. */
	private static final class Face {
		final int id;
		final ByteBuffer data;
		final STBTTFontinfo info;
		final float unitsPerEm;

		Face(int id, String resource) throws java.io.IOException {
			this.id = id;
			try (InputStream in = SolarFont.class.getResourceAsStream(resource)) {
				byte[] raw = in.readAllBytes();
				data = MemoryUtil.memAlloc(raw.length).put(raw).flip();
			}
			info = STBTTFontinfo.create();
			if (!STBTruetype.stbtt_InitFont(info, data)) throw new IllegalStateException("bad font " + resource);
			unitsPerEm = 1f / STBTruetype.stbtt_ScaleForMappingEmToPixels(info, 1f);
		}
	}

	private static Face inter;
	private static Face icons;
	private static STBTTFontinfo info;
	private static float unitsPerEm;
	private static int faceId;
	private static DynamicTexture texture;
	private static final Map<Key, Entry> CACHE = new HashMap<>();
	private static int penX;
	private static int penY;
	private static int rowH;
	private static boolean failed;

	private SolarFont() {}

	private static boolean ready() {
		if (failed) return false;
		if (texture != null) return true;
		try {
			inter = new Face(0, "/assets/solarclient/font/inter-semibold.ttf");
			icons = new Face(1, "/assets/solarclient/font/tabler-subset.ttf");
			use(inter);
			texture = new DynamicTexture("solarclient font", ATLAS, ATLAS, true);
			Minecraft.getInstance().getTextureManager().register(ATLAS_ID, texture);
			return true;
		} catch (Throwable t) {
			failed = true;
			return false;
		}
	}

	/** Selects the face the helpers below work on (single render thread). */
	private static void use(Face f) {
		info = f.info;
		unitsPerEm = f.unitsPerEm;
		faceId = f.id;
	}

	private static float scale(float px) {
		return px / unitsPerEm;
	}

	private static int glyph(int cp) {
		return STBTruetype.stbtt_FindGlyphIndex(info, cp);
	}

	private static float advance(int glyph, float px) {
		try (MemoryStack stack = MemoryStack.stackPush()) {
			var adv = stack.mallocInt(1);
			var lsb = stack.mallocInt(1);
			STBTruetype.stbtt_GetGlyphHMetrics(info, glyph, adv, lsb);
			return adv.get(0) * scale(px);
		}
	}

	private static float capHeight(float px) {
		try (MemoryStack stack = MemoryStack.stackPush()) {
			var x0 = stack.mallocInt(1);
			var y0 = stack.mallocInt(1);
			var x1 = stack.mallocInt(1);
			var y1 = stack.mallocInt(1);
			if (STBTruetype.stbtt_GetGlyphBox(info, glyph('H'), x0, y0, x1, y1)) return y1.get(0) * scale(px);
		}
		return 0.72f * px;
	}

	private static float widthPx(String s, float px) {
		float w = 0f;
		for (int i = 0; i < s.length(); ) {
			int cp = s.codePointAt(i);
			i += Character.charCount(cp);
			w += advance(glyph(cp), px);
		}
		return w;
	}

	private static float guiScale() {
		return Math.max(1, Minecraft.getInstance().getWindow().getGuiScale());
	}

	/** Width in GUI units of a string drawn at the given size (in GUI units). */
	public static float width(String s, float size) {
		return width(s, size, 0f);
	}

	/** Same, with extra letter spacing (GUI units) after every glyph. */
	public static float width(String s, float size, float tracking) {
		if (!ready()) return Minecraft.getInstance().font.width(s);
		use(inter);
		float scale = guiScale();
		return (widthPx(s, size * scale) + tracking * scale * s.codePointCount(0, s.length())) / scale;
	}

	/** Height of capital letters, in GUI units. */
	public static float cap(float size) {
		if (!ready()) return 7f;
		use(inter);
		float scale = guiScale();
		return capHeight(size * scale) / scale;
	}

	private static Entry entry(int glyph, float px, int sub) {
		Key key = new Key(faceId, glyph, Math.round(px * 100f), sub);
		Entry e = CACHE.get(key);
		if (e != null) return e;
		e = rasterise(glyph, px, sub);
		CACHE.put(key, e);
		return e;
	}

	private static Entry rasterise(int glyph, float px, int sub) {
		float sc = scale(px);
		float shift = sub / 4f;
		try (MemoryStack stack = MemoryStack.stackPush()) {
			var x0 = stack.mallocInt(1);
			var y0 = stack.mallocInt(1);
			var x1 = stack.mallocInt(1);
			var y1 = stack.mallocInt(1);
			STBTruetype.stbtt_GetGlyphBitmapBoxSubpixel(info, glyph, sc, sc, shift, 0f, x0, y0, x1, y1);
			int w = x1.get(0) - x0.get(0);
			int h = y1.get(0) - y0.get(0);
			if (w <= 0 || h <= 0) return EMPTY;
			int pw = w + 2;
			int ph = h + 2; // a clear pixel round each glyph so linear sampling never reaches a neighbour
			if (penX + pw > ATLAS) {
				penX = 0;
				penY += rowH;
				rowH = 0;
			}
			if (penY + ph > ATLAS) {
				// full: start again (glyphs are cheap to redo)
				CACHE.clear();
				texture.getPixels().fillRect(0, 0, ATLAS, ATLAS, 0);
				penX = 0;
				penY = 0;
				rowH = 0;
			}
			ByteBuffer bitmap = MemoryUtil.memAlloc(w * h);
			try {
				STBTruetype.stbtt_MakeGlyphBitmapSubpixel(info, bitmap, w, h, w, sc, sc, shift, 0f, glyph);
				NativeImage img = texture.getPixels();
				for (int yy = 0; yy < h; yy++) {
					for (int xx = 0; xx < w; xx++) {
						int a = bitmap.get(yy * w + xx) & 0xFF;
						img.setPixel(penX + 1 + xx, penY + 1 + yy, (a << 24) | 0xFFFFFF);
					}
				}
			} finally {
				MemoryUtil.memFree(bitmap);
			}
			Entry out = new Entry(penX + 1, penY + 1, w, h, x0.get(0), y0.get(0));
			penX += pw;
			rowH = Math.max(rowH, ph);
			dirty = true;
			return out;
		}
	}

	private static boolean dirty;

	/**
	 * Draws text with its left edge at guiX and its baseline at guiBaseline (GUI units), size in GUI units
	 * (the em size). Returns the width in GUI units.
	 */
	public static float draw(GuiGraphicsExtractor g, String s, float guiX, float guiBaseline, float size, int argb) {
		return draw(g, s, guiX, guiBaseline, size, argb, 0f);
	}

	public static float draw(GuiGraphicsExtractor g, String s, float guiX, float guiBaseline, float size, int argb, float tracking) {
		if (!ready()) {
			Minecraft mc = Minecraft.getInstance();
			g.text(mc.font, s, Math.round(guiX), Math.round(guiBaseline) - 7, argb, false);
			return mc.font.width(s);
		}
		use(inter);
		float scale = guiScale();
		float px = size * scale;
		float penPx = guiX * scale;
		float baselinePx = Math.round(guiBaseline * scale);
		float total = 0f;

		g.pose().pushMatrix();
		g.pose().scale(1.0F / scale, 1.0F / scale);
		for (int i = 0; i < s.length(); ) {
			int cp = s.codePointAt(i);
			i += Character.charCount(cp);
			int gl = glyph(cp);
			int whole = (int) Math.floor(penPx);
			int sub = Math.min(3, (int) ((penPx - whole) * 4f));
			Entry e = entry(gl, px, sub);
			if (e.w > 0) {
				if (dirty) {
					texture.upload();
					dirty = false;
				}
				g.blit(RenderPipelines.GUI_TEXTURED, ATLAS_ID, whole + e.xoff, (int) baselinePx + e.yoff, (float) e.u, (float) e.v, e.w, e.h, e.w, e.h, ATLAS, ATLAS, argb);
			}
			float adv = advance(gl, px) + tracking * scale;
			penPx += adv;
			total += adv;
		}
		g.pose().popMatrix();
		if (dirty) {
			texture.upload();
			dirty = false;
		}
		return total / scale;
	}

	/** Draws centred horizontally on guiCentreX, with capital letters centred vertically on guiCentreY. */
	public static void drawCentred(GuiGraphicsExtractor g, String s, float guiCentreX, float guiCentreY, float size, int argb) {
		drawCentred(g, s, guiCentreX, guiCentreY, size, argb, 0f);
	}

	public static void drawCentred(GuiGraphicsExtractor g, String s, float guiCentreX, float guiCentreY, float size, int argb, float tracking) {
		float w = width(s, size, tracking) - tracking;
		float baseline = guiCentreY + cap(size) / 2f;
		draw(g, s, guiCentreX - w / 2f, baseline, size, argb, tracking);
	}

	/** Draws a Tabler icon (by code point), centred on (cx, cy) in GUI units, size = em in GUI units. */
	public static void icon(GuiGraphicsExtractor g, int codePoint, float cx, float cy, float size, int argb) {
		if (!ready()) return;
		use(icons);
		try {
			float scale = guiScale();
			float px = size * scale;
			int gl = glyph(codePoint);
			float sc = scale(px);
			int left;
			int top;
			try (MemoryStack stack = MemoryStack.stackPush()) {
				var x0 = stack.mallocInt(1);
				var y0 = stack.mallocInt(1);
				var x1 = stack.mallocInt(1);
				var y1 = stack.mallocInt(1);
				STBTruetype.stbtt_GetGlyphBitmapBoxSubpixel(info, gl, sc, sc, 0f, 0f, x0, y0, x1, y1);
				left = (x0.get(0) + x1.get(0)) / 2;
				top = (y0.get(0) + y1.get(0)) / 2;
			}
			// pen position such that the glyph's ink box is centred on (cx, cy) in pixels
			int whole = Math.round(cx * scale) - left;
			int baseline = Math.round(cy * scale) - top;
			Entry e = entry(gl, px, 0);
			if (e.w <= 0) return;
			if (dirty) {
				texture.upload();
				dirty = false;
			}
			g.pose().pushMatrix();
			g.pose().scale(1.0F / scale, 1.0F / scale);
			g.blit(RenderPipelines.GUI_TEXTURED, ATLAS_ID, whole + e.xoff, baseline + e.yoff, (float) e.u, (float) e.v, e.w, e.h, e.w, e.h, ATLAS, ATLAS, argb);
			g.pose().popMatrix();
			if (dirty) {
				texture.upload();
				dirty = false;
			}
		} finally {
			use(inter);
		}
	}
}

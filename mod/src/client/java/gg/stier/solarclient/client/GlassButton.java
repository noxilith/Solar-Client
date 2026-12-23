package gg.stier.solarclient.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import net.minecraft.util.ARGB;

/** "Liquid glass" button look for the main menu, drawn with plain fills. */
public final class GlassButton {
	private static final Style FONT = Style.EMPTY.withFont(new FontDescription.Resource(Identifier.fromNamespaceAndPath("solarclient", "glass")));
	private static final int SUN = 0xFFAB2E;

	private GlassButton() {}

	private static int argb(int alpha, int rgb) {
		return (Math.max(0, Math.min(255, alpha)) << 24) | (rgb & 0xFFFFFF);
	}

	/** Horizontal inset of each row for a rounded rectangle of height h and corner radius r. */
	private static int[] insets(int h, int r) {
		int[] in = new int[h];
		for (int i = 0; i < h; i++) {
			int d = Math.min(i, h - 1 - i);
			if (d >= r) continue;
			double dy = r - d - 0.5;
			in[i] = (int) Math.round(r - Math.sqrt(Math.max(0, r * r - dy * dy)));
		}
		return in;
	}

	/** "Minecraft Realms" -> "Minecraft realms": only the first letter capitalised. */
	private static String sentenceCase(String s) {
		if (s.isEmpty()) return s;
		String lower = s.toLowerCase(java.util.Locale.ROOT);
		return lower.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + lower.substring(1);
	}

	public static void draw(GuiGraphicsExtractor g, int x, int y, int w, int h, Component label, boolean hovered, boolean active) {
		background(g, x, y, w, h, hovered, active);
		int color = active ? (hovered ? 0xFFFFF1DA : 0xFFFFFFFF) : 0xFFA8A8B0;
		SolarFont.drawCentred(g, sentenceCase(label.getString()), x + w / 2f, y + h / 2f, 9.0F, color);
	}

	private static final Identifier ANY_TEXTURE = Identifier.fromNamespaceAndPath("solarclient", "textures/gui/title/logo.png");
	private static final int TEX_W = 1003;
	private static final int TEX_H = 145;
	/** Must match PAD in glass.fsh. */
	private static final int PAD = 3;

	/** Just the glass, for buttons that draw their own icon on top. Rendered by the glass shader. */
	public static void background(GuiGraphicsExtractor g, int x, int y, int w, int h, boolean hovered, boolean active) {
		int state = !active ? 255 : hovered ? 128 : 0;
		int qw = Math.min(255, w + 2 * PAD);
		int qh = Math.min(255, h + 2 * PAD);
		g.blit(GlassPipeline.GLASS, ANY_TEXTURE, x - PAD, y - PAD, 0.0F, 0.0F, qw, qh, TEX_W, TEX_H, TEX_W, TEX_H, ARGB.color(255, qw, qh, state));
	}

	/** A solid rounded shape in one of the shader's styles (10 panel, 20 card, 30 green, 40 red, 50 blue, 60 gray, 70 chip, 80 field; +1 = hovered). */
	public static void shape(GuiGraphicsExtractor g, int x, int y, int w, int h, int mode) {
		int div = mode == 10 ? 2 : 1;
		int qw = Math.min(255, (w + 2 * PAD) / div);
		int qh = Math.min(255, (h + 2 * PAD) / div);
		g.blit(GlassPipeline.GLASS, ANY_TEXTURE, x - PAD, y - PAD, 0.0F, 0.0F, w + 2 * PAD, h + 2 * PAD, TEX_W, TEX_H, TEX_W, TEX_H, ARGB.color(255, qw, qh, mode));
	}
}

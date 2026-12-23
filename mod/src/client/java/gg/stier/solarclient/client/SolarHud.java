package gg.stier.solarclient.client;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/** The Solar HUD: a few lines of live info. The editor draws the same thing with sample values. */
public final class SolarHud {
	private static final int SUN = 0xFFFFAB2E;
	private static final int TEXT = 0xFFFFFFFF;
	private static final int DIM = 0xFFB8BCCB;
	public static final int ORIGIN_X = 4;
	public static final int ORIGIN_Y = 4;

	private record Line(String text, int color) {}

	private SolarHud() {}

	private static List<Line> lines(boolean sample) {
		Minecraft mc = Minecraft.getInstance();
		SolarConfig cfg = SolarConfig.get();
		List<Line> out = new ArrayList<>();
		out.add(new Line("Solar", SUN));
		if (cfg.fps) out.add(new Line((sample ? 144 : mc.getFps()) + " FPS", TEXT));
		if (cfg.coords) {
			double x = sample || mc.player == null ? 128.0 : mc.player.getX();
			double y = sample || mc.player == null ? 64.0 : mc.player.getY();
			double z = sample || mc.player == null ? -256.0 : mc.player.getZ();
			out.add(new Line(String.format("XYZ %.0f %.0f %.0f", x, y, z), DIM));
		}
		if (cfg.ping) {
			if (sample) {
				out.add(new Line("24 ms", DIM));
			} else {
				var conn = mc.getConnection();
				var info = conn == null || mc.player == null ? null : conn.getPlayerInfo(mc.player.getUUID());
				if (info != null && !mc.hasSingleplayerServer()) out.add(new Line(info.getLatency() + " ms", DIM));
			}
		}
		return out;
	}

	/** Size of the HUD block (for the editor's box). */
	public static int[] size(Font font) {
		List<Line> lines = lines(true);
		int w = 0;
		for (Line l : lines) w = Math.max(w, font.width(l.text));
		return new int[] {w + 2, lines.size() * (font.lineHeight + 2)};
	}

	private static void draw(GuiGraphicsExtractor g, int x, int y, boolean sample) {
		var font = Minecraft.getInstance().font;
		int line = font.lineHeight + 2;
		for (Line l : lines(sample)) {
			g.text(font, l.text, x, y, l.color, true);
			y += line;
		}
	}

	public static void drawPreview(GuiGraphicsExtractor g, int x, int y) {
		draw(g, x, y, true);
	}

	public static void drawHud(GuiGraphicsExtractor g) {
		Minecraft mc = Minecraft.getInstance();
		if (!SolarConfig.get().hud || mc.player == null || mc.getDebugOverlay().showDebugScreen()) return;
		if (mc.gui.screen() instanceof SolarEditScreen) return; // the editor draws its own preview
		int[] off = HudElement.SOLAR.offset();
		draw(g, ORIGIN_X + off[0], ORIGIN_Y + off[1], false);
	}
}

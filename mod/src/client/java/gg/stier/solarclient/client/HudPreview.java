package gg.stier.solarclient.client;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

/** Sample versions of the HUD elements, drawn in the editor so there is something to move. */
public final class HudPreview {
	private static final Identifier BAR_BG = Identifier.withDefaultNamespace("boss_bar/pink_background");
	private static final Identifier BAR_FILL = Identifier.withDefaultNamespace("boss_bar/pink_progress");

	public static final String[][] SCORE_ROWS = {
			{"Alex", "12"}, {"Steve", "9"}, {"Notch", "7"}, {"Herobrine", "3"}, {"Villager", "1"}
	};
	private static final String SCORE_TITLE = "Solar Client";

	private HudPreview() {}

	public static int scoreboardWidth(Font font) {
		int w = font.width(SCORE_TITLE);
		int spacer = font.width(": ");
		for (String[] r : SCORE_ROWS) w = Math.max(w, font.width(r[0]) + spacer + font.width(r[1]));
		return w;
	}

	/** x,y = top left of the element's box. */
	public static void boss(GuiGraphicsExtractor g, Font font, int x, int y) {
		Component name = Component.literal("Ender Dragon");
		g.text(font, name, x + 91 - font.width(name) / 2, y, -1);
		g.blitSprite(RenderPipelines.GUI_TEXTURED, BAR_BG, 182, 5, 0, 0, x, y + 9, 182, 5);
		g.blitSprite(RenderPipelines.GUI_TEXTURED, BAR_FILL, 182, 5, 0, 0, x, y + 9, 128, 5);
	}

	public static void scoreboard(GuiGraphicsExtractor g, Font font, int x, int y) {
		int width = scoreboardWidth(font);
		int rows = SCORE_ROWS.length;
		int left = x + 2;
		int right = x + width + 7;
		int bottom = y + 10 + rows * 9;
		int headerY = bottom - rows * 9;
		g.fill(x, y, right, headerY - 1, 0x66000000);
		g.fill(x, headerY - 1, right, bottom, 0x4D000000);
		g.text(font, SCORE_TITLE, left + width / 2 - font.width(SCORE_TITLE) / 2, headerY - 9, -1, false);
		for (int i = 0; i < rows; i++) {
			int ry = bottom - (rows - i) * 9;
			g.text(font, SCORE_ROWS[i][0], left, ry, -1, false);
			String score = SCORE_ROWS[i][1];
			g.text(font, score, right - 2 - font.width(score), ry, 0xFFFF5555, false);
		}
	}
}

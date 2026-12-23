package gg.stier.solarclient.client;

import net.minecraft.client.gui.GuiGraphicsExtractor;

/** Moves a vanilla HUD element by the offset set in the editor. */
public final class HudOffset {
	private HudOffset() {}

	public static void push(GuiGraphicsExtractor g, HudElement e) {
		g.pose().pushMatrix();
		if (net.minecraft.client.Minecraft.getInstance().gui.screen() instanceof SolarEditScreen) {
			g.pose().translate(-100000.0F, 0.0F); // the editor draws its own preview
			return;
		}
		int[] off = e.offset();
		g.pose().translate(off[0], off[1]);
	}

	public static void pop(GuiGraphicsExtractor g) {
		g.pose().popMatrix();
	}
}

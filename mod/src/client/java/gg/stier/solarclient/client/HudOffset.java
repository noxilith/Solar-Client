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
		int sw = g.guiWidth();
		int sh = g.guiHeight();
		HudElement.Box b = e.box(sw, sh);
		HudElement.Box base = e.base(sw, sh);
		float s = e.scale();
		g.pose().translate(b.x(), b.y());
		g.pose().scale(s, s);
		g.pose().translate(-base.x(), -base.y());
	}

	public static void pop(GuiGraphicsExtractor g) {
		g.pose().popMatrix();
	}
}

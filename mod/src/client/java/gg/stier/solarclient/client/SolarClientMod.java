package gg.stier.solarclient.client;

import net.fabricmc.api.ClientModInitializer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;

/** Solar Client's built-in mod. It needs nothing but Fabric Loader (no Fabric API), so it loads anywhere. */
public class SolarClientMod implements ClientModInitializer {
	@Override
	public void onInitializeClient() {
		// Development aid: SOLAR_DEBUG_SHOT=<seconds> (and SOLAR_DEBUG_DIR) saves a screenshot of whatever is on screen, then quits.
		String delay = System.getenv("SOLAR_DEBUG_SHOT");
		if (delay != null && !delay.isBlank()) {
			Thread t = new Thread(() -> {
				try {
					Thread.sleep(Long.parseLong(delay.trim()) * 1000L);
					Minecraft mc = Minecraft.getInstance();
					mc.execute(() -> {
						String which = System.getenv("SOLAR_DEBUG_SCREEN");
						if ("edit".equals(which) || "drag".equals(which)) mc.gui.setScreen(new SolarEditScreen(new net.minecraft.client.gui.screens.TitleScreen()));
						else if ("mods".equals(which)) mc.gui.setScreen(new SolarModsScreen(new net.minecraft.client.gui.screens.TitleScreen()));
						else if (!(mc.gui.screen() instanceof net.minecraft.client.gui.screens.TitleScreen)) mc.gui.setScreen(new net.minecraft.client.gui.screens.TitleScreen());
					});
					Thread.sleep(3000L);
					if ("drag".equals(System.getenv("SOLAR_DEBUG_SCREEN"))) {
						// grab the Solar HUD box and pull it near the horizontal centre, mid-drag
						mc.execute(() -> {
							var screen = mc.gui.screen();
							int w = mc.getWindow().getGuiScaledWidth();
							var info = new net.minecraft.client.input.MouseButtonInfo(1, 0);
							screen.mouseClicked(new net.minecraft.client.input.MouseButtonEvent(10, 10, info), false);
							screen.mouseDragged(new net.minecraft.client.input.MouseButtonEvent((w - SolarHud.size(mc.font)[0]) / 2 + 2 + 6, 140, info), 0, 0);
						});
						Thread.sleep(1500L);
					}
					mc.execute(() -> Screenshot.grab(new java.io.File(System.getenv().getOrDefault("SOLAR_DEBUG_DIR", mc.gameDirectory.getPath())), mc.gameRenderer.mainRenderTarget(), msg -> {}));
					Thread.sleep(4000L);
					mc.execute(mc::stop);
				} catch (Throwable ignored) {
				}
			}, "solar-debug-shot");
			t.setDaemon(true);
			t.start();
		}
	}
}

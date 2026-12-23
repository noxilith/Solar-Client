package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.HudElement;
import gg.stier.solarclient.client.HudOffset;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.Hud;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Lets the editor move the boss bar and the scoreboard. */
@Mixin(Hud.class)
public abstract class HudMovesMixin {
	@Inject(method = "extractBossOverlay", at = @At("HEAD"))
	private void solarclient$bossIn(GuiGraphicsExtractor g, DeltaTracker d, CallbackInfo ci) {
		HudOffset.push(g, HudElement.BOSSBAR);
	}

	@Inject(method = "extractBossOverlay", at = @At("RETURN"))
	private void solarclient$bossOut(GuiGraphicsExtractor g, DeltaTracker d, CallbackInfo ci) {
		HudOffset.pop(g);
	}

	@Inject(method = "extractScoreboardSidebar", at = @At("HEAD"))
	private void solarclient$sideIn(GuiGraphicsExtractor g, DeltaTracker d, CallbackInfo ci) {
		HudOffset.push(g, HudElement.SCOREBOARD);
	}

	@Inject(method = "extractScoreboardSidebar", at = @At("RETURN"))
	private void solarclient$sideOut(GuiGraphicsExtractor g, DeltaTracker d, CallbackInfo ci) {
		HudOffset.pop(g);
	}
}

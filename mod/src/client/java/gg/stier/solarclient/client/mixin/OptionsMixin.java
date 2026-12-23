package gg.stier.solarclient.client.mixin;

import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** The title screen always uses 75% blur (7.5 of 10, rounded to 8), whatever the menu blur setting is. */
@Mixin(Options.class)
public abstract class OptionsMixin {
	@Inject(method = "getMenuBackgroundBlurriness", at = @At("HEAD"), cancellable = true)
	private void solarclient$titleBlur(CallbackInfoReturnable<Integer> cir) {
		Minecraft mc = Minecraft.getInstance();
		if (gg.stier.solarclient.client.SolarConfig.get().menu && mc != null && mc.gui != null && mc.gui.screen() instanceof TitleScreen) cir.setReturnValue(8);
	}
}

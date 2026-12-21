package dev.soulshale.nested;

import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import net.fabricmc.api.ModInitializer;

/** A mod shipped inside another mod's jar (Jar-in-Jar), loaded by Fabric Loader on its own. */
public final class NestedTestMod implements ModInitializer {
  @Override
  public void onInitialize() {
    Soulshale.registerCommand(
        "nested-ping",
        "Answers from the nested mod",
        ctx -> CommandResult.reply("pong from the nested mod"));
  }
}

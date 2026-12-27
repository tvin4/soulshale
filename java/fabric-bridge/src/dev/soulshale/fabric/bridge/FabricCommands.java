package dev.soulshale.fabric.bridge;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import dev.soulshale.fabric.api.CommandResult;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.class_2168;
import net.minecraft.class_2170;
import net.minecraft.class_7157;

/**
 * Bridge between Fabric API's {@code CommandRegistrationCallback} and the Soulshale command
 * bridge. Constructing {@link class_2170} runs the real fabric-command-api-v2 Mixin, which calls
 * the registered Fabric mod callbacks with the Brigadier dispatcher. Every root literal of the
 * dispatcher becomes a Soulshale command whose argument line is parsed by Brigadier, so mods
 * keep their argument types and command tree.
 */
public final class FabricCommands {
  private FabricCommands() {}

  /** Runs Fabric API's command registration if that module is installed. */
  public static void registerAll() {
    try {
      class_2170 commands = new class_2170(class_2170.class_5364.DEDICATED, class_7157.INSTANCE);
      bridge(commands.method_9235());
    } catch (Throwable t) {
      BridgeServer.log("error", "Fabric command API registration failed: " + t);
    }
  }

  private static void bridge(CommandDispatcher<class_2168> dispatcher) {
    List<String> roots = new ArrayList<>();
    for (var node : dispatcher.getRoot().getChildren()) {
      if (node.getCommand() != null || !node.getChildren().isEmpty()) {
        roots.add(node.getName());
      }
    }
    for (String root : roots) {
      BridgeRuntime.registerCommand(
          root,
          "Fabric API command",
          ctx -> {
            class_2168 source =
                new class_2168(ctx.getSenderName(), ctx.getSenderUuid(), ctx.isPlayer());
            String argLine = ctx.getArgLine();
            String input = argLine.isEmpty() ? root : root + " " + argLine;
            try {
              int result = dispatcher.execute(input, source);
              String feedback = source.soulshaleFeedback();
              String message = "result=" + result;
              if (!feedback.isEmpty()) {
                message += " message=" + feedback;
              }
              return CommandResult.reply(message);
            } catch (CommandSyntaxException e) {
              return CommandResult.fail(e.getMessage());
            }
          });
    }
  }
}

package dev.soulshale.fabric.bridge;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import dev.soulshale.fabric.api.CommandResult;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.class_2168;
import net.minecraft.class_2170;
import net.minecraft.class_7157;

/**
 * Bridge between Fabric API's {@code CommandRegistrationCallback} and the Soulshale command
 * bridge. The callback class is loaded reflectively because the bridge jar does not bundle
 * Fabric API: it is present only when a server installs the published Fabric API module. Every
 * root literal of the Brigadier dispatcher becomes a Soulshale command whose argument line is
 * parsed by Brigadier, so the mod keeps its argument types and suggestion tree.
 */
public final class FabricCommands {
  private FabricCommands() {}

  /** Runs the Fabric API callback if that module is installed; a missing module is fine. */
  public static void registerAll() {
    Class<?> callbackClass;
    try {
      callbackClass = Class.forName("net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback");
    } catch (ClassNotFoundException e) {
      return;
    }
    try {
      Field eventField = callbackClass.getField("EVENT");
      Object event = eventField.get(null);
      Object invoker = event.getClass().getMethod("invoker").invoke(event);
      CommandDispatcher<class_2168> dispatcher = new CommandDispatcher<>();
      Method register =
          callbackClass.getMethod(
              "register",
              CommandDispatcher.class,
              class_7157.class,
              class_2170.class_5364.class);
      register.invoke(invoker, dispatcher, class_7157.INSTANCE, class_2170.class_5364.DEDICATED);
      bridge(dispatcher);
    } catch (ReflectiveOperationException e) {
      BridgeServer.log("error", "Fabric command API registration failed: " + rootCause(e));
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

  private static Throwable rootCause(Throwable error) {
    Throwable current = error;
    while (current.getCause() != null) {
      current = current.getCause();
    }
    return current;
  }
}

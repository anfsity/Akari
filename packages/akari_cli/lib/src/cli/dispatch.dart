import 'dart:io';

import 'arguments.dart';
import 'definition.dart';
import 'installation.dart';
import 'usage.dart';
import 'completion.dart';
import '../commands/development.dart';
import '../commands/greetd_test.dart';
import '../commands/login.dart';
import '../commands/scripts.dart';
import '../execution/paths.dart';

Future<int> runCliCommand(CliCommand command, CliArguments input) async {
  // Installed service commands retain their own argument boundary; they can
  // run without preparing a theme, a run directory, or development reports.
  final arguments = input.raw;
  if (command.scriptPath != null ||
      command.name == 'script list' ||
      command.name == 'script run') {
    return runScriptCommand(command, input, findRepositoryRoot());
  }
  switch (command.name) {
    case 'script':
    case 'toolchain':
    case 'docs':
    case 'greetd-test':
    case 'login':
    case 'splash':
      getCliOptionValues(command, arguments);
      writeCliUsage(command);
      return 0;
    case 'install':
    case 'uninstall':
    case 'login configure-keyring':
    case 'login enable-gaze':
    case 'login disable-gaze':
      return runLoginCommand(
        command,
        arguments,
        repoRoot: findRepositoryRoot(),
      );
    case 'login enable':
    case 'login disable':
    case 'login rollback':
    case 'login status':
    case 'login logs':
    case 'splash enable':
    case 'splash disable':
    case 'splash status':
      return runLoginCommand(
        command,
        arguments,
        repoRoot: _findOptionalRepositoryRoot(),
      );
    case 'greetd-test install':
    case 'greetd-test start':
    case 'greetd-test restore':
    case 'greetd-test status':
    case 'greetd-test logs':
      return runGreetdTestCommand(
        command,
        arguments,
        repoRoot: command.name == 'greetd-test install'
            ? findRepositoryRoot()
            : null,
      );
    case 'completion':
      final values = getCliOptionValues(command, arguments);
      stdout.write(
        getShellCompletion(values['--shell'] ?? getDefaultCliShell()),
      );
      return 0;
    case 'install cli':
      final repoRoot = findRepositoryRoot();
      final values = getCliOptionValues(command, arguments);
      final shell = values['--shell'] ?? getDefaultCliShell();
      final home = findUserHomeDirectory(
        requiredMessage: 'HOME is required for installation.',
      ).path;
      final rcDirectory = shell == 'zsh'
          ? Platform.environment['ZDOTDIR'] ?? home
          : home;
      await installCli(
        repoRoot: repoRoot,
        prefix: Directory(values['--prefix'] ?? '$home/.local').absolute,
        rcFile: File(values['--rc'] ?? '$rcDirectory/.${shell}rc').absolute,
        shell: shell,
      );
      return 0;
    default:
      final repoRoot = findRepositoryRoot();
      return runDevelopmentCommand(
        DevCommandOptions.parse(command, input),
        repoRoot,
      );
  }
}

Directory? _findOptionalRepositoryRoot() {
  try {
    return findRepositoryRoot();
  } on StateError {
    return null;
  }
}

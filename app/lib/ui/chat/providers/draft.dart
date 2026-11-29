import "dart:async";

import "package:chattes/domain/models/message_body.dart";
import "package:chattes/ui/chat/providers/messages.dart";
import "package:chattes/ui/core/debouncer.dart";
import "package:flutter_riverpod/flutter_riverpod.dart";
import "package:shared_preferences/shared_preferences.dart";

final draftProvider = NotifierProvider.autoDispose.family(DraftNotifier.new);

final draftTextProvider = AsyncNotifierProvider.autoDispose.family(
  DraftTextNotifier.new,
);

final draftAttachmentsProvider = AsyncNotifierProvider.autoDispose.family(
  DraftAttachmentsNotifier.new,
);

class DraftNotifier extends Notifier<MessageBody> {
  DraftNotifier(this.chatId);

  final int chatId;

  @override
  MessageBody build() {
    final text = ref.watch(draftTextProvider(chatId)).value ?? "";
    final attachments =
        ref.watch(draftAttachmentsProvider(chatId)).value ?? const [];

    return .new(text: text, attachments: attachments);
  }

  Future<bool> send() async {
    final value = state;
    if (value.isEmpty) {
      return false;
    }

    final added = await ref.read(messagesProvider(chatId).notifier).add(value);
    if (!added) {
      return false;
    }

    ref.read(draftTextProvider(chatId).notifier).set(null);
    ref.read(draftAttachmentsProvider(chatId).notifier).set(null);

    state = const .new();
    return true;
  }
}

class DraftTextNotifier extends AsyncNotifier<String?> {
  DraftTextNotifier(this.chatId);

  final int chatId;
  late final String _key = "chat:$chatId:draft:text";
  final Debouncer _saveDebouncer = Debouncer(milliseconds: 300);

  @override
  Future<String> build() async {
    final instance = await SharedPreferences.getInstance();
    final value = instance.getString(_key);

    ref.onDispose(() => _saveDebouncer.dispose());

    return value ?? "";
  }

  Future<void> set(String? value) async {
    if (state is! AsyncData) {
      return;
    }

    final oldValue = state.value;
    if (value == oldValue) {
      return;
    }

    if (value == null) {
      _saveDebouncer.cancel();

      final instance = await SharedPreferences.getInstance();
      instance.remove(_key);

      state = AsyncData(null);
      return;
    }

    _saveDebouncer.run(() async {
      final instance = await SharedPreferences.getInstance();
      await instance.setString(_key, value);
    });

    state = AsyncData(value);
  }
}

class DraftAttachmentsNotifier extends AsyncNotifier<List<String>?> {
  DraftAttachmentsNotifier(this.chatId);

  final int chatId;
  late final String _key = "chat:$chatId:draft:attachments";
  final Debouncer _saveDebouncer = Debouncer(milliseconds: 300);

  @override
  Future<List<String>> build() async {
    final instance = await SharedPreferences.getInstance();
    final attachments = instance.getStringList(_key);

    ref.onDispose(() => _saveDebouncer.dispose());

    return attachments ?? const [];
  }

  Future<void> set(List<String>? value) async {
    if (state is! AsyncData) {
      return;
    }

    final oldValue = state.value;
    if (value == oldValue) {
      return;
    }

    if (value == null) {
      _saveDebouncer.cancel();

      final instance = await SharedPreferences.getInstance();
      instance.remove(_key);

      state = AsyncData(null);
      return;
    }

    _saveDebouncer.run(() async {
      final instance = await SharedPreferences.getInstance();
      await instance.setStringList(_key, value);
    });

    state = AsyncData(value);
  }

  Future<void> addAll(Iterable<String> attachments) async {
    final oldValue = state.value;
    if (oldValue == null) {
      return;
    }

    final value = [...oldValue, ...attachments];

    _saveDebouncer.run(() async {
      final instance = await SharedPreferences.getInstance();
      await instance.setStringList(_key, value);
    });

    state = AsyncData(value);
  }

  Future<void> removeAt(int index) async {
    final oldValue = state.value;
    if (oldValue == null) {
      return;
    }

    final value = [...oldValue];
    value.removeAt(index);

    _saveDebouncer.run(() async {
      final instance = await SharedPreferences.getInstance();
      await instance.setStringList(_key, value);
    });

    state = AsyncData(value);
  }
}

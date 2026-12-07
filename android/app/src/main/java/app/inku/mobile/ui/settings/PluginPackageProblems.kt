package app.inku.mobile.ui.settings

import org.json.JSONObject

/**
 * A plugin package problem in words (Swift `PluginPackageProblems`, which
 * mirrors Web plugin-package-problems.ts). An unknown code is shown as it is.
 */
internal object PluginPackageProblems {
    private val messages: Map<String, Pair<String, String>> = mapOf(
        "invalid_json" to ("JSON として読めません。" to "The file is not valid JSON."),
        "package_too_large" to ("ファイルが大きすぎます。" to "The file is too large."),
        "not_an_object" to ("{ } のオブジェクトでなければなりません。" to "Must be an object ({ })."),
        "unknown_field" to ("知らない欄です。綴りを確かめるか、欄を消してください。" to "Unknown field. Check its spelling or remove it."),
        "wrong_schema" to ("schema は inku.plugin-package.v2 にします。" to "schema must be inku.plugin-package.v2."),
        "rewrite_as_v2" to ("古い形式（v1）のファイルです。inku.plugin-package.v2 に書き直して入れ直してください。" to "This file uses the old v1 format. Rewrite it as inku.plugin-package.v2 and install it again."),
        "definition_requires_v2" to ("定義を v2 の形で書き直してください。" to "Rewrite the definition in v2 form."),
        "example_without_name" to ("例文では括弧つきの主の名で語を呼んでください。" to "Use the braced primary name in the example."),
        "invalid_identifier" to ("英字で始め、英数字・_・- だけで書きます。" to "Start with a letter and use only letters, digits, _ and -."),
        "invalid_semantic_version" to ("バージョンは 1.0.0 の形で書きます。" to "Write the version as 1.0.0."),
        "not_a_string" to ("文字列で書きます。" to "Must be a string."),
        "not_a_list_of_strings" to ("文字列の配列で書きます。" to "Must be a list of strings."),
        "text_too_long" to ("長すぎます。" to "Too long."),
        "no_words" to ("words に語が一つもありません。" to "words has no words."),
        "too_many_words" to ("語が多すぎます。" to "Too many words."),
        "namespace_differs_from_package" to ("定義の namespace が package の namespace と違います。" to "The definition's namespace differs from the package's."),
        "id_differs_from_directory" to ("置き場所のフォルダの名前と、ファイルの namespace.name が違います。" to "The folder's name differs from the file's namespace.name."),
        "invalid_package_id" to ("プラグインの id は namespace.name の形です。" to "A plugin id has the form namespace.name."),
        "bundled_package_id" to ("同梱の Nature.leaves と同じ id は使えません。" to "The id of the bundled Nature.leaves package cannot be used."),
        "no_note" to ("note_ja か note_en に、何の物かを一文で書いてください。" to "Write one sentence about the word in note_ja or note_en."),
        "invalid_canonical_definition" to ("定義の形が正しくありません。" to "The definition is not well formed."),
        "unknown_json_field" to ("定義に知らない欄があります。" to "The definition has an unknown field."),
        "duplicate_qualified_name" to ("同じ名前（正式名か別名）の語が package の中に二つあります。" to "Two words in the package share a name or alias."),
        "unknown_semantic_id" to ("歳時記に無い語です（例: 色の pink）。DDL の手引きにある値から選びます。" to "Not a Saijiki word (e.g. the color pink). Choose a value from the DDL reference."),
        "unknown_semantic_category" to ("category の綴りが違います。" to "The category is misspelled."),
        "unknown_semantic_field" to ("emit に無い欄の名前です。" to "Not a field emit has."),
        "semantic_field_requires_matching_reference" to ("欄と語の分類が合いません。" to "The field and the word's category do not match."),
        "geometry_field_requires_exact_decimal" to ("位置・寸法は exact_decimal で書きます。" to "Write positions and sizes with exact_decimal."),
        "invalid_count_parameter" to ("個数の引数の範囲・候補が決まりに合いません。" to "The count parameter’s range or choices break the rules."),
        "invalid_repeat_count" to ("repeat の count が整数でないか、maximum を超えます。" to "repeat's count is not an integer or exceeds maximum."),
        "unbounded_repeat" to ("repeat の maximum が 0 です。" to "repeat's maximum is 0."),
        "undefined_parameter" to ("宣言していない引数を読んでいます。" to "Reads a parameter that is not declared."),
        "undefined_local" to ("範囲の外の index・binding を読んでいます。" to "Reads an index or binding outside its scope."),
        "undefined_anchor" to ("relation の from・to が binding や anchor の名前と合いません。" to "relation's from or to names no binding or anchor."),
        "invalid_alias" to ("別名に使えない文字があります。" to "The alias has characters it may not."),
        "duplicate_alias" to ("別名が見出しや他の別名と重なります。" to "The alias repeats the heading or another alias."),
        "component_cycle" to ("部品が自分自身を呼んでいます。" to "A component calls itself."),
        "name_taken" to ("この名前は、もう入っている別のプラグインが使っています。" to "Another installed plugin already uses this name."),
        "name_is_core_word" to ("基本語と同じ名は使えません。" to "A plugin name cannot be a core word."),
        "invalid_plugin_name" to ("見える名に使えない文字か空白があります。" to "The visible name has invalid characters or spacing."),
        "invalid_plugin_id" to ("語の id は英字で始まる識別子にします。" to "The word id must be an identifier starting with a letter."),
        "invalid_plugin_kind" to ("kind は object か scene にします。" to "kind must be object or scene."),
        "invalid_plugin_aspect" to ("物の縦横比は整数二つを : でつなぎます。" to "Write an object aspect as two integers separated by :."),
        "invalid_plugin_counter" to ("物の助数詞は使える値から選びます。" to "Choose a supported object counter."),
        "object_count_parameter" to ("物の語に個数を受ける引数は置けません。" to "An object word cannot declare a count receiver."),
        "scene_has_aspect" to ("情景の語に縦横比は置けません。" to "A scene word cannot have an aspect."),
        "scene_has_counter" to ("情景の語に助数詞は置けません。" to "A scene word cannot have a counter."),
        "duplicate_plugin_name" to ("同じ見える名が定義内で重なっています。" to "A visible name repeats within the definition."),
        "anchor_requires_one_explicit_position" to ("anchor に明示位置を一つ書いてください。" to "Give the anchor exactly one explicit position."),
        "argument_type_mismatch" to ("引数に渡した値の型が合いません。" to "An argument has the wrong type."),
        "count_parameter_in_component" to ("部品内では個数を受ける引数を宣言できません。" to "A component cannot declare the count receiver."),
        "duplicate_anchor_or_binding" to ("anchor または binding の名が重なっています。" to "An anchor or binding name repeats."),
        "duplicate_count_parameter" to ("個数を受ける引数が複数あります。" to "More than one parameter receives count."),
        "duplicate_local_binding" to ("局所 binding の名が重なっています。" to "A local binding name repeats."),
        "empty_cycle" to ("cycle に候補がありません。" to "The cycle has no choices."),
        "empty_transform" to ("transform に変更がありません。" to "The transform has no changes."),
        "empty_vary" to ("vary に候補がありません。" to "The vary statement has no choices."),
        "external_component_reference" to ("別の定義の部品は呼べません。" to "A component from another definition cannot be used."),
        "heterogeneous_cycle" to ("cycle の候補は同じ型にします。" to "Cycle choices must have the same type."),
        "invalid_anchor_or_binding_id" to ("anchor または binding の識別子が正しくありません。" to "The anchor or binding identifier is invalid."),
        "invalid_component_id" to ("部品の識別子が正しくありません。" to "The component identifier is invalid."),
        "invalid_cycle_index" to ("cycle の添字が範囲外です。" to "The cycle index is out of range."),
        "invalid_emit_count_type" to ("emit の個数は整数にします。" to "An emit count must be an integer."),
        "invalid_endpoint_target" to ("端点の対象が使える形ではありません。" to "The endpoint target is invalid."),
        "invalid_local_binding_id" to ("局所 binding の識別子が正しくありません。" to "The local binding identifier is invalid."),
        "invalid_parameter_id" to ("引数の識別子が正しくありません。" to "The parameter identifier is invalid."),
        "invalid_semantic_dimension" to ("意味語の次元が合いません。" to "The semantic dimension is invalid."),
        "invalid_vary_domain" to ("vary の範囲が正しくありません。" to "The vary domain is invalid."),
        "invalid_vary_range" to ("vary の値の範囲が正しくありません。" to "The vary range is invalid."),
        "invalid_vary_source" to ("vary の参照元が正しくありません。" to "The vary source is invalid."),
        "missing_argument" to ("必須の引数がありません。" to "A required argument is missing."),
        "non_finite_number" to ("有限でない数は使えません。" to "A number must be finite."),
        "path_position_requires_connected" to ("経路上の位置には connected の関係が必要です。" to "A path position needs a connected relation."),
        "path_position_requires_number" to ("経路上の位置は数で指定します。" to "A path position must be numeric."),
        "resource_bound_overflow" to ("定義の資源上限を超えます。" to "The definition exceeds its resource bound."),
        "transform_requires_number" to ("transform の値は数にします。" to "A transform value must be numeric."),
        "undefined_component" to ("呼んだ部品が定義されていません。" to "The component is not defined."),
        "unknown_anchor_field" to ("anchor に無い欄です。" to "The anchor has no such field."),
        "unknown_argument" to ("宣言していない引数を渡しています。" to "An undeclared argument was passed."),
        "unknown_schema" to ("定義の schema が正しくありません。" to "The definition schema is unknown."),
        "vary_choice_type_mismatch" to ("vary の候補の型が合いません。" to "A vary choice has the wrong type."),
        "macro_binding_count_out_of_range" to ("例文の個数が、定義が受ける範囲の外です。" to "The example's count is outside the range the definition takes."),
        "macro_resolution_missing_lock" to ("例文の語が見つかりません。名前の綴りか、定義の誤りを確かめてください。" to "The example's word is not found. Check its spelling or the definition."),
        "compiler_diagnostics" to ("例文が DDL として描けません。" to "The example does not draw as DDL."),
        "example_draws_nothing" to ("例文を描いても、何も描かれません。" to "The example draws nothing."),
        "example_not_drawn" to ("例文を描けませんでした。" to "The example could not be drawn."),
        "not_a_png" to ("PNG の画像ではありません。" to "Not a PNG picture."),
        "image_too_large" to ("画像が大きすぎます。" to "The picture is too large."),
        "preview_needs_zip" to ("絵（preview）は zip の中の PNG を名指します。JSON だけのファイルでは使えません。" to "preview names a PNG inside a zip; a JSON file alone cannot have one."),
        "preview_not_found" to ("zip の中に、この名前の PNG がありません。" to "The zip has no PNG by this name."),
        "invalid_preview_path" to ("絵の場所は、zip の中の場所で書きます（「..」や「/」で始まる場所は使えません）。" to "Write the place inside the zip (not starting with \"/\" and without \"..\")."),
        "invalid_zip" to ("zip として読めません。" to "Not a readable zip."),
        "not_base64" to ("ファイルを送れませんでした（base64 でない）。" to "The file could not be sent (not base64)."),
        "archive_too_large" to ("zip が大きすぎます。" to "The zip is too large."),
        "too_many_archive_members" to ("zip の中のファイルが多すぎます。" to "The zip holds too many files."),
        "archive_without_package_json" to ("zip の一番上に package.json がありません。" to "The zip has no package.json at its top."),
        "not_utf8" to ("package.json が UTF-8 ではありません。" to "package.json is not UTF-8."),
    )

    /** `path message（detail）`, as Swift writes it in both languages. */
    fun text(problem: JSONObject, english: Boolean): String {
        val code = problem.opt("code") as? String ?: ""
        val message = messages[code]?.let { if (english) it.second else it.first } ?: code
        val detail = problem.opt("detail") as? String ?: ""
        val path = problem.opt("path") as? String ?: ""
        return (if (path.isEmpty()) "" else "$path ") + message + (if (detail.isEmpty()) "" else "（$detail）")
    }

    /** A failure code of an operation: its problem text when it has one, else the code itself. */
    fun failure(code: String, english: Boolean): String = messages[code]?.let { if (english) it.second else it.first } ?: code

    /** How many codes have words (Swift's table has 97). */
    internal val size: Int get() = messages.size
}

using System.Collections;
using System.Reflection;
using System.Text;
using Stj = System.Text.Json;
using Nodes = System.Text.Json.Nodes;

// Arguments: package namespace, package assembly, schema directory, rows file,
// answers file. Reads each row's text as its named type, records whether
// EvaluateSchema accepts it, and, when the row asks, rebuilds the JSON from the
// type's accessors, walking the document's schema.
internal static class Harness
{
    private static readonly Dictionary<string, Stj.JsonElement> Schemas = new();

    private static int Main(string[] args)
    {
        var (space, assembly) = (args[0], Assembly.LoadFrom(args[1]));
        foreach (var path in Directory.GetFiles(args[2], "*.json"))
        {
            var name = Path.GetFileNameWithoutExtension(path);
            if (name != "index")
            {
                Schemas[name] = Stj.JsonDocument.Parse(File.ReadAllText(path)).RootElement;
            }
        }

        var answers = new Nodes.JsonArray();
        foreach (var row in Stj.JsonDocument.Parse(File.ReadAllText(args[3])).RootElement.EnumerateArray())
        {
            var answer = new Nodes.JsonObject { ["id"] = row.GetProperty("id").GetString() };
            answers.Add(answer);
            var type = row.GetProperty("type").GetString()!;
            // A reserved name has the type <Name>Model, and the name itself may
            // then be a type the generator declares.
            var found = assembly.GetType(space + "." + type + "Model") ?? assembly.GetType(space + "." + type);
            if (found is null)
            {
                answer["missing"] = true;
                continue;
            }

            try
            {
                var parse = found.GetMethod("ParseValue", new[] { typeof(string), typeof(Corvus.Text.Json.JsonDocumentOptions) })!;
                var value = parse.Invoke(null, new object[] { row.GetProperty("json").GetString()!, default(Corvus.Text.Json.JsonDocumentOptions) })!;
                var evaluate = found.GetMethod("EvaluateSchema")!;
                answer["valid"] = (bool)evaluate.Invoke(value, new object?[] { null })!;
                if (row.GetProperty("rebuild").GetBoolean())
                {
                    var written = new StringBuilder();
                    Rebuild(value, Schemas[type], written);
                    answer["json"] = written.ToString();
                }
            }
            catch (Exception error)
            {
                answer["error"] = (error.InnerException ?? error).ToString();
            }
        }

        File.WriteAllText(args[4], answers.ToJsonString());
        return 0;
    }

    private static string Kind(object value) =>
        value.GetType().GetProperty("ValueKind")!.GetValue(value)!.ToString()!;

    // The text of a value that has no parts: the accessor of the value alone.
    private static void Leaf(object value, StringBuilder output)
    {
        using var buffer = new MemoryStream();
        using (var writer = new Corvus.Text.Json.Utf8JsonWriter(buffer))
        {
            var write = value.GetType().GetMethod("WriteTo", new[] { typeof(Corvus.Text.Json.Utf8JsonWriter) })!;
            write.Invoke(value, new object[] { writer });
        }

        output.Append(Encoding.UTF8.GetString(buffer.ToArray()));
    }

    private static object? Accessor(object value, string name)
    {
        var type = value.GetType();
        var names = type.GetNestedType("JsonPropertyNames");
        var field = names?.GetFields(BindingFlags.Public | BindingFlags.Static)
            .FirstOrDefault(found => found.FieldType == typeof(string) && (string)found.GetRawConstantValue()! == name);
        return field is null ? null : type.GetProperty(field.Name)!.GetValue(value);
    }

    // The alternatives the value matches, through the TryGetAs accessors.
    private static IEnumerable<object> Alternatives(object value)
    {
        foreach (var method in value.GetType().GetMethods(BindingFlags.Public | BindingFlags.Instance))
        {
            var parameters = method.GetParameters();
            if (!method.Name.StartsWith("TryGetAs", StringComparison.Ordinal)
                || method.IsGenericMethod
                || parameters.Length != 1
                || !parameters[0].IsOut)
            {
                continue;
            }

            var arguments = new object?[] { null };
            if ((bool)method.Invoke(value, arguments)!)
            {
                yield return arguments[0]!;
            }
        }
    }

    private static void Rebuild(object value, Stj.JsonElement schema, StringBuilder output)
    {
        if (schema.TryGetProperty("$ref", out var reference))
        {
            var target = reference.GetString()!;
            Rebuild(value, Schemas[target.Substring(2, target.Length - 7)], output);
        }
        else if (schema.TryGetProperty("anyOf", out var nullable))
        {
            if (Kind(value) == "Null")
            {
                output.Append("null");
                return;
            }

            var other = nullable.EnumerateArray().First(branch =>
                !(branch.TryGetProperty("type", out var type) && type.GetString() == "null"));
            var inner = Alternatives(value).FirstOrDefault(found => Kind(found) != "Null");
            Rebuild(inner ?? value, other, output);
        }
        else if (schema.TryGetProperty("oneOf", out var variants))
        {
            var chosen = Alternatives(value).Single();
            var tag = new StringBuilder();
            Leaf(Accessor(chosen, "kind")!, tag);
            var name = Stj.JsonDocument.Parse(tag.ToString()).RootElement.GetString();
            var branch = variants.EnumerateArray().First(found =>
                found.GetProperty("properties").GetProperty("kind").GetProperty("const").GetString() == name);
            Rebuild(chosen, branch, output);
        }
        else if (schema.TryGetProperty("allOf", out var restrictions))
        {
            var held = restrictions.EnumerateArray().FirstOrDefault(branch => branch.TryGetProperty("$ref", out _));
            Rebuild(value, held.ValueKind == Stj.JsonValueKind.Object ? held : restrictions[0], output);
        }
        else if (Is(schema, "array") && Kind(value) == "Array")
        {
            var items = schema.TryGetProperty("items", out var found) ? found : default;
            output.Append('[');
            var first = true;
            foreach (var item in (IEnumerable)value.GetType().GetMethod("EnumerateArray", Type.EmptyTypes)!.Invoke(value, null)!)
            {
                output.Append(first ? "" : ",");
                first = false;
                if (items.ValueKind == Stj.JsonValueKind.Object)
                {
                    Rebuild(item!, items, output);
                }
                else
                {
                    Leaf(item!, output);
                }
            }

            output.Append(']');
        }
        else if (Is(schema, "object") && Kind(value) == "Object")
        {
            Members(value, schema, output);
        }
        else if (schema.TryGetProperty("type", out _) || schema.TryGetProperty("enum", out _) || schema.TryGetProperty("const", out _))
        {
            if (Kind(value) is "Object" or "Array")
            {
                throw new InvalidOperationException("a scalar holds " + Kind(value));
            }

            Leaf(value, output);
        }
        else
        {
            // An unrestricted value: the value is the accessor.
            Leaf(value, output);
        }
    }

    private static bool Is(Stj.JsonElement schema, string type) =>
        schema.TryGetProperty("type", out var found) && found.GetString() == type;

    private static void Members(object value, Stj.JsonElement schema, StringBuilder output)
    {
        output.Append('{');
        var first = true;
        var declared = new HashSet<string>(StringComparer.Ordinal);
        void Name(string name)
        {
            output.Append(first ? "" : ",").Append(Stj.JsonSerializer.Serialize(name)).Append(':');
            first = false;
        }

        if (schema.TryGetProperty("properties", out var properties))
        {
            foreach (var property in properties.EnumerateObject())
            {
                declared.Add(property.Name);
                var member = Accessor(value, property.Name)
                    ?? throw new InvalidOperationException("no accessor for " + property.Name);
                if (Kind(member) != "Undefined")
                {
                    Name(property.Name);
                    Rebuild(member, property.Value, output);
                }
            }
        }

        var closed = schema.TryGetProperty("additionalProperties", out var extra)
            && extra.ValueKind == Stj.JsonValueKind.False;
        if (!closed)
        {
            var enumerate = value.GetType().GetMethod("EnumerateObject", Type.EmptyTypes)!;
            foreach (var entry in (IEnumerable)enumerate.Invoke(value, null)!)
            {
                var name = (string)entry!.GetType().GetProperty("Name")!.GetValue(entry)!;
                if (declared.Contains(name))
                {
                    continue;
                }

                Name(name);
                var held = entry.GetType().GetProperty("Value")!.GetValue(entry)!;
                if (extra.ValueKind == Stj.JsonValueKind.Object)
                {
                    Rebuild(held, extra, output);
                }
                else
                {
                    Leaf(held, output);
                }
            }
        }

        output.Append('}');
    }
}

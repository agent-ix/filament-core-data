import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;

/**
 * Arguments: package, mapper class, rows file, answers file, classes directory.
 * Decodes each row's text into its named class and writes it back, and lists
 * every field of the package whose type holds Object.
 */
public final class Harness {
    public static void main(String[] args) throws Exception {
        String pkg = args[0];
        ObjectMapper mapper =
                (ObjectMapper) Class.forName(pkg + "." + args[1]).getMethod("mapper").invoke(null);
        ObjectMapper plain = new ObjectMapper();
        ArrayNode answers = plain.createArrayNode();
        for (JsonNode row : plain.readTree(new File(args[2]))) {
            ObjectNode answer = answers.addObject();
            answer.put("id", row.get("id").asText());
            try {
                Class<?> type = Class.forName(pkg + "." + row.get("type").asText());
                Object value = mapper.readValue(row.get("json").asText(), type);
                answer.put("json", mapper.writeValueAsString(value));
            } catch (Exception error) {
                answer.put("error", error.toString());
            }
        }
        ObjectNode report = plain.createObjectNode();
        report.set("answers", answers);
        ArrayNode untyped = report.putArray("untyped");
        File directory = new File(args[4], pkg.replace('.', '/'));
        for (File file : directory.listFiles()) {
            String name = file.getName().replaceAll("\\.class$", "");
            for (Field field : Class.forName(pkg + "." + name).getDeclaredFields()) {
                if (!Modifier.isStatic(field.getModifiers())
                        && field.getGenericType().getTypeName().contains("java.lang.Object")) {
                    untyped.add(name + "." + field.getName());
                }
            }
        }
        plain.writeValue(new File(args[3]), report);
    }
}

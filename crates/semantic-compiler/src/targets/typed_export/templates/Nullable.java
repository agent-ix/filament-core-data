package @PACKAGE@;

import com.fasterxml.jackson.annotation.JsonValue;
import com.fasterxml.jackson.core.JsonParser;
import com.fasterxml.jackson.databind.BeanProperty;
import com.fasterxml.jackson.databind.DeserializationContext;
import com.fasterxml.jackson.databind.JavaType;
import com.fasterxml.jackson.databind.JsonDeserializer;
import com.fasterxml.jackson.databind.annotation.JsonDeserialize;
import com.fasterxml.jackson.databind.deser.ContextualDeserializer;
import java.io.IOException;
import java.util.Objects;

/**
 * A member that may hold an explicit null. An absent member is a Java null
 * reference; a member written as JSON null is {@link #nil()}.
 */
@JsonDeserialize(using = Nullable.Reader.class)
public final class Nullable<T> {
    private final T value;

    private Nullable(T value) {
        this.value = value;
    }

    /** A present value. */
    public static <T> Nullable<T> of(T value) {
        return new Nullable<>(Objects.requireNonNull(value));
    }

    /** An explicit null. */
    public static <T> Nullable<T> nil() {
        return new Nullable<>(null);
    }

    public boolean isNil() {
        return value == null;
    }

    /** The value, or null for an explicit null. */
    @JsonValue
    public T value() {
        return value;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Nullable<?> that && Objects.equals(value, that.value);
    }

    @Override
    public int hashCode() {
        return Objects.hashCode(value);
    }

    @Override
    public String toString() {
        return String.valueOf(value);
    }

    static final class Reader extends JsonDeserializer<Nullable<?>>
            implements ContextualDeserializer {
        private final JavaType inner;

        Reader() {
            this(null);
        }

        private Reader(JavaType inner) {
            this.inner = inner;
        }

        @Override
        public JsonDeserializer<?> createContextual(
                DeserializationContext context, BeanProperty property) {
            JavaType type = context.getContextualType();
            if (type == null && property != null) {
                type = property.getType();
            }
            return new Reader(type.containedTypeOrUnknown(0));
        }

        @Override
        public Nullable<?> deserialize(JsonParser parser, DeserializationContext context)
                throws IOException {
            Object read = context.readValue(parser, inner);
            return Nullable.of(read);
        }

        @Override
        public Nullable<?> getNullValue(DeserializationContext context) {
            return Nullable.nil();
        }
    }
}

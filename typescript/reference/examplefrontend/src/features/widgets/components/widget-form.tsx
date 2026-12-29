import {
  useRef,
  useState,
  type ReactNode,
  type RefObject,
  type SyntheticEvent,
} from "react";
import { ApiError } from "../../../lib/api/errors.js";
import {
  createWidgetFormSchema,
  type CreateWidgetForm,
} from "../api/widget-schemas.js";
import { useCreateWidget } from "../hooks/widget-queries.js";

type FormErrors = Partial<Record<keyof CreateWidgetForm, string>>;
type Submission = Readonly<{ content: string; idempotencyKey: string }>;

export function WidgetForm(): ReactNode {
  const mutation = useCreateWidget();
  const [errors, setErrors] = useState<FormErrors>({});
  const nameRef = useRef<HTMLInputElement>(null);
  const descriptionRef = useRef<HTMLTextAreaElement>(null);
  const submission = useRef<Submission>(undefined);

  /** A retry of the same values keeps the key, so it cannot create twice. */
  function idempotencyKeyFor(values: CreateWidgetForm): string {
    const content = JSON.stringify(values);
    if (submission.current?.content !== content) {
      submission.current = { content, idempotencyKey: crypto.randomUUID() };
    }
    return submission.current.idempotencyKey;
  }

  function handleSubmit(
    event: SyntheticEvent<HTMLFormElement, SubmitEvent>,
  ): void {
    event.preventDefault();
    const form = event.currentTarget;
    const parsed = createWidgetFormSchema.safeParse(
      Object.fromEntries(new FormData(form)),
    );
    if (!parsed.success) {
      const found = readErrors(parsed.error);
      setErrors(found);
      const firstInvalid = found.name === undefined ? descriptionRef : nameRef;
      firstInvalid.current?.focus();
      return;
    }
    setErrors({});
    const { name, description } = parsed.data;
    mutation.mutate(
      {
        idempotencyKey: idempotencyKeyFor(parsed.data),
        name,
        description: description === "" ? null : description,
      },
      {
        onSuccess: () => {
          submission.current = undefined;
          form.reset();
        },
      },
    );
  }

  return (
    <section aria-labelledby="create-widget-heading">
      <h2 id="create-widget-heading">Create widget</h2>
      {Object.keys(errors).length > 0 ? (
        <p role="alert">Correct the highlighted fields.</p>
      ) : null}
      {mutation.isError ? <SubmitError error={mutation.error} /> : null}
      <form onSubmit={handleSubmit} noValidate>
        <WidgetFields
          errors={errors}
          nameRef={nameRef}
          descriptionRef={descriptionRef}
        />
        <button type="submit" disabled={mutation.isPending}>
          {mutation.isPending ? "Creating…" : "Create widget"}
        </button>
      </form>
    </section>
  );
}

function SubmitError({ error }: Readonly<{ error: Error }>): ReactNode {
  const problem = error instanceof ApiError ? error : undefined;
  if (problem?.code === "widget_name_taken") {
    return (
      <p role="alert">A widget with that name exists. Use another name.</p>
    );
  }
  return (
    <p role="alert">
      The widget could not be created. Try again.
      {problem?.requestId === undefined
        ? null
        : ` Reference: ${problem.requestId}`}
    </p>
  );
}

function WidgetFields({
  errors,
  nameRef,
  descriptionRef,
}: Readonly<{
  errors: FormErrors;
  nameRef: RefObject<HTMLInputElement | null>;
  descriptionRef: RefObject<HTMLTextAreaElement | null>;
}>): ReactNode {
  return (
    <>
      <label htmlFor="widget-name">Name</label>
      <input
        id="widget-name"
        ref={nameRef}
        name="name"
        maxLength={100}
        {...describeError("name-error", errors.name)}
      />
      <FieldError id="name-error" message={errors.name} />
      <label htmlFor="widget-description">Description</label>
      <textarea
        id="widget-description"
        ref={descriptionRef}
        name="description"
        maxLength={500}
        {...describeError("description-error", errors.description)}
      />
      <FieldError id="description-error" message={errors.description} />
    </>
  );
}

function describeError(id: string, message: string | undefined) {
  return message === undefined
    ? {}
    : { "aria-invalid": true, "aria-describedby": id };
}

function FieldError({
  id,
  message,
}: Readonly<{ id: string; message: string | undefined }>): ReactNode {
  return message === undefined ? null : <span id={id}>{message}</span>;
}

function readErrors(error: {
  readonly issues: readonly {
    readonly path: readonly PropertyKey[];
    readonly message: string;
  }[];
}): FormErrors {
  const errors: FormErrors = {};
  for (const { path, message } of error.issues) {
    const field = path[0];
    if (field === "name" || field === "description") errors[field] ??= message;
  }
  return errors;
}
